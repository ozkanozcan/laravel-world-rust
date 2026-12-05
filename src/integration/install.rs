use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

use crate::geonames::parse_city_line;
use crate::integration::config::WorldConfig;
use crate::integration::seed::{BATCH, upsert_cities};
use crate::model::City;
use crate::world;

/// The GeoNames city lists `world:install` can download: places of at least 500, 1000, 5000 or 15000 people.
pub const DATASETS: [u32; 4] = [500, 1000, 5000, 15_000];

/// A download is refused when more than one line in this many is malformed (once at least 100 lines were read).
const BAD_LINE_RATIO: u64 = 20;

/// Why [`install_cities`] failed. Nothing is written for the errors raised before the parse starts (everything up to
/// `NotGeoNames`); later ones leave the rows already upserted in place, and running the install again is safe.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InstallError {
    /// The dataset is not one of [`DATASETS`].
    #[error("Unsupported dataset [{0}]. Use 500, 1000, 5000 or 15000.")]
    UnsupportedDataset(u32),
    /// The HTTP client could not be built or the request failed.
    #[error("Download failed: {0}")]
    Http(String),
    /// The server answered with a status other than 2xx.
    #[error("Download failed: the server answered {0}.")]
    Status(u16),
    /// The download or the unpacked file is bigger than `WORLD_INSTALL_MAX_MB` allows.
    #[error("The download is larger than the {0} MB limit (WORLD_INSTALL_MAX_MB).")]
    TooLarge(u64),
    /// The download is not a zip archive.
    #[error("The download is not a zip archive.")]
    NotAZip,
    /// The archive does not hold the expected file.
    #[error("The archive has no {0}.")]
    MissingEntry(String),
    /// The first line of the file is not a GeoNames city line.
    #[error("The file is not in the GeoNames cities format: {0}.")]
    NotGeoNames(String),
    /// Too many malformed lines.
    #[error("The file has too many malformed lines ({bad} of {total}).")]
    TooManyBadLines {
        /// Malformed lines.
        bad: u64,
        /// Lines read.
        total: u64,
    },
    /// A file could not be written or read.
    #[error("I/O error: {0}")]
    Io(String),
    /// A database query failed.
    #[error("Database error: {0}")]
    Database(String),
}

/// What [`install_cities`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InstallReport {
    /// The dataset, for example `1000`.
    pub dataset: u32,
    /// Bytes downloaded.
    pub bytes: u64,
    /// Non-empty lines read.
    pub lines: u64,
    /// Cities inserted or updated.
    pub cities: u64,
    /// Lines that were not valid city lines.
    pub malformed: u64,
    /// Valid lines of a country the crate does not know (retired codes), skipped.
    pub unknown_country: u64,
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one...
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}

/// A file that is removed when the value is dropped.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

static FILES: AtomicU64 = AtomicU64::new(0);

/// Download `cities{dataset}.zip` from GeoNames and upsert its rows into the `cities` table.
///
/// The file is fetched into a temporary file (never executed, size capped by `WORLD_INSTALL_MAX_MB`), checked to be a
/// zip holding `cities{dataset}.txt`, and its lines are parsed one by one and upserted in batches of 500 by
/// `geoname_id`, so memory stays flat. The first line must be a valid GeoNames city line, and at most one line in 20
/// may be malformed. Cities of countries the crate does not know are skipped. The data is downloaded from GeoNames
/// onto your server at run time; this crate never redistributes it.
///
/// The countries and states must exist (`world:seed` writes them; the `world:install` command does it first). Needs an
/// application scope and the tables of `laravel migrate`.
///
/// # Errors
/// [`InstallError`] for a bad dataset, a failed or oversized download, a file that is not GeoNames data, or a database
/// error.
pub async fn install_cities(config: &WorldConfig, dataset: u32) -> Result<InstallReport, InstallError> {
    if !DATASETS.contains(&dataset) {
        return Err(InstallError::UnsupportedDataset(dataset));
    }

    install_tls_provider();

    let max = config.install_max_mb.saturating_mul(1024 * 1024);
    let url = format!("{}/cities{dataset}.zip", config.geonames_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(Duration::from(config.install_timeout))
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(3))
        .build()
        .map_err(|error| InstallError::Http(error.without_url().to_string()))?;
    let (file, bytes) = download(&client, &url, max, config.install_max_mb).await?;

    let entry = format!("cities{dataset}.txt");
    let path = file.0.clone();
    let (sender, mut receiver) = mpsc::channel::<Vec<City>>(4);
    let parser = tokio::task::spawn_blocking(move || read_zip(&path, &entry, max.saturating_mul(30), &sender));
    let mut report = InstallReport {
        dataset,
        bytes,
        ..InstallReport::default()
    };

    while let Some(batch) = receiver.recv().await {
        report.cities += upsert_cities(&batch)
            .await
            .map_err(|error| InstallError::Database(error.to_string()))?;
    }

    let stats = parser.await.map_err(|error| InstallError::Io(error.to_string()))??;

    report.lines = stats.lines;
    report.malformed = stats.malformed;
    report.unknown_country = stats.unknown_country;

    drop(file);

    Ok(report)
}

async fn download(client: &reqwest::Client, url: &str, max: u64, max_mb: u64) -> Result<(TempFile, u64), InstallError> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|error| InstallError::Http(error.without_url().to_string()))?;

    if !response.status().is_success() {
        return Err(InstallError::Status(response.status().as_u16()));
    }

    if response.content_length().is_some_and(|length| length > max) {
        return Err(InstallError::TooLarge(max_mb));
    }

    let path = std::env::temp_dir().join(format!(
        "laravel-world-{}-{}.zip",
        std::process::id(),
        FILES.fetch_add(1, Ordering::Relaxed)
    ));
    // `create_new` refuses to follow a pre-planted file or link.
    let mut out = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .await
        .map_err(|error| InstallError::Io(error.to_string()))?;
    let guard = TempFile(path);
    let mut written = 0_u64;
    let mut magic: Vec<u8> = Vec::with_capacity(4);

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| InstallError::Http(error.without_url().to_string()))?
    {
        written += chunk.len() as u64;

        if written > max {
            return Err(InstallError::TooLarge(max_mb));
        }

        if magic.len() < 4 {
            magic.extend(chunk.iter().take(4 - magic.len()));
        }

        out.write_all(&chunk)
            .await
            .map_err(|error| InstallError::Io(error.to_string()))?;
    }

    out.flush().await.map_err(|error| InstallError::Io(error.to_string()))?;
    drop(out);

    if magic != b"PK\x03\x04" {
        return Err(InstallError::NotAZip);
    }

    Ok((guard, written))
}

#[derive(Debug, Default)]
struct ParseStats {
    lines: u64,
    malformed: u64,
    unknown_country: u64,
}

/// Stream the entry's lines, parse them and send them on in batches. Runs on a blocking thread.
fn read_zip(
    path: &Path,
    entry: &str,
    unpacked_max: u64,
    sender: &mpsc::Sender<Vec<City>>,
) -> Result<ParseStats, InstallError> {
    let file = File::open(path).map_err(|error| InstallError::Io(error.to_string()))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| InstallError::NotAZip)?;
    let member = archive
        .by_name(entry)
        .map_err(|_| InstallError::MissingEntry(entry.to_owned()))?;

    if member.size() > unpacked_max {
        return Err(InstallError::TooLarge(unpacked_max / (30 * 1024 * 1024)));
    }

    // Do not trust the declared size: stop reading at the cap whatever the archive says.
    let mut reader = BufReader::new(member.take(unpacked_max.saturating_add(1)));
    let mut stats = ParseStats::default();
    let mut batch: Vec<City> = Vec::with_capacity(BATCH);
    let mut line: Vec<u8> = Vec::new();
    let mut total = 0_u64;

    loop {
        line.clear();

        let read = reader
            .read_until(b'\n', &mut line)
            .map_err(|error| InstallError::Io(error.to_string()))?;

        if read == 0 {
            break;
        }

        total += read as u64;

        if total > unpacked_max {
            return Err(InstallError::TooLarge(unpacked_max / (30 * 1024 * 1024)));
        }

        let text = std::str::from_utf8(&line)
            .unwrap_or_default()
            .trim_end_matches(['\r', '\n']);

        if text.trim().is_empty() {
            continue;
        }

        stats.lines += 1;

        match parse_city_line(text) {
            Ok(city) if world().country(&city.country).is_some() => {
                batch.push(city);

                if batch.len() >= BATCH && sender.blocking_send(std::mem::take(&mut batch)).is_err() {
                    // The receiver is gone: the caller has already failed and reports why.
                    return Ok(stats);
                }
            }
            Ok(_) => stats.unknown_country += 1,
            Err(error) => {
                if stats.lines == 1 {
                    return Err(InstallError::NotGeoNames(error.reason().to_owned()));
                }

                stats.malformed += 1;

                if stats.lines >= 100 && stats.malformed * BAD_LINE_RATIO > stats.lines {
                    return Err(InstallError::TooManyBadLines {
                        bad: stats.malformed,
                        total: stats.lines,
                    });
                }
            }
        }
    }

    if !batch.is_empty() {
        let _ = sender.blocking_send(batch);
    }

    if stats.lines >= 1 && stats.malformed * BAD_LINE_RATIO > stats.lines && stats.lines >= 100 {
        return Err(InstallError::TooManyBadLines {
            bad: stats.malformed,
            total: stats.lines,
        });
    }

    Ok(stats)
}
