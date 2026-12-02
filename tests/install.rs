//! `world:install` and `install_cities` against wiremock serving a tiny fixture zip. Nothing touches the network.
#![cfg(feature = "database")]

mod common;

use std::io::{Cursor, Write};

use laravel::Application;
use laravel::testing::prelude::*;
use laravel_world::{InstallError, WorldCity, WorldConfig, install_cities};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ISTANBUL: &str = "745044\tIstanbul\tIstanbul\tConstantinople\t41.01384\t28.94966\tP\tPPLA\tTR\t\t34\t\t\t\t15701602\t\t39\tEurope/Istanbul\t2025-05-04";
const NEW_VILLAGE: &str =
    "9990001\tTestk\u{f6}y\tTestkoey\t\t40.5\t29.5\tP\tPPL\tTR\t\t16\t\t\t\t1200\t\t100\tEurope/Istanbul\t2025-01-01";
const BERLIN: &str =
    "2950159\tBerlin\tBerlin\t\t52.52437\t13.41053\tP\tPPLC\tDE\t\t16\t\t\t\t3426354\t\t74\tEurope/Berlin\t2025-05-01";
const NO_STATE: &str =
    "9990002\tIslet\tIslet\t\t10.5\t20.5\tT\tISL\tFK\t\t00\t\t\t\t0\t\t1\tAtlantic/Stanley\t2025-01-01";
const RETIRED_COUNTRY: &str =
    "9990003\tOld Town\tOld Town\t\t12.0\t12.0\tP\tPPL\tAN\t\t00\t\t\t\t5000\t\t1\tAmerica/Curacao\t2025-01-01";

fn zip(entry: &str, lines: &[&str]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));

    writer
        .start_file(entry, zip::write::SimpleFileOptions::default())
        .expect("entry starts");
    writer.write_all(lines.join("\n").as_bytes()).expect("entry is written");
    writer.write_all(b"\n").expect("entry is written");

    writer.finish().expect("zip finishes").into_inner()
}

async fn serve(file: &str, body: Vec<u8>) -> MockServer {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path(format!("/{file}")))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
        .mount(&server)
        .await;

    server
}

async fn app_for(server: &MockServer) -> Application {
    common::migrated(
        common::configure()
            .with_env("WORLD_GEONAMES_URL", server.uri())
            .with_env("WORLD_INSTALL_MAX_MB", "1")
            .create(),
    )
    .await
}

async fn city_count(app: &Application) -> u64 {
    app.scope(async || Ok::<_, laravel::Error>(WorldCity::query().count().await?))
        .await
        .expect("count runs")
}

async fn install(app: &Application, dataset: u32) -> Result<laravel_world::InstallReport, InstallError> {
    let config = app.config().section::<WorldConfig>().clone();

    app.scope(async || Ok::<_, laravel::Error>(install_cities(&config, dataset).await))
        .await
        .expect("the scope runs")
}

#[tokio::test]
async fn the_command_downloads_and_upserts_the_cities() {
    let server = serve(
        "cities1000.zip",
        zip(
            "cities1000.txt",
            &[ISTANBUL, NEW_VILLAGE, BERLIN, NO_STATE, RETIRED_COUNTRY, "garbage line"],
        ),
    )
    .await;
    let app = app_for(&server).await;

    app.command("world:install --cities=1000")
        .await
        .assert_successful()
        .assert_error_output_contains("Downloading cities1000.zip")
        .assert_error_output_contains("Installed 4 cities from cities1000.zip")
        .assert_error_output_contains("Skipped 1 malformed and 1 of unknown countries");

    assert_eq!(city_count(&app).await, 4);
    // The countries and states the cities point to were seeded first.
    app.assert_database_count("countries", 250).await;
    app.assert_database_count("states", 3865).await;

    app.scope(async || {
        let village = WorldCity::query()
            .filter(WorldCity::geoname_id.eq(9_990_001_i64))
            .first()
            .await?
            .expect("the village is installed");

        assert_eq!(village.name, "Testköy");
        assert_eq!(village.ascii_name, "Testkoey");
        assert_eq!(village.country_code, "TR");
        assert_eq!(village.state_code.as_deref(), Some("16"));
        assert_eq!(village.population, 1200);
        assert_eq!(village.timezone.as_deref(), Some("Europe/Istanbul"));

        let islet = WorldCity::query()
            .filter(WorldCity::geoname_id.eq(9_990_002_i64))
            .first()
            .await?
            .expect("the islet is installed");

        // admin1 "00" means no state and is stored as none.
        assert_eq!(islet.state_code, None);

        Ok::<_, laravel::Error>(())
    })
    .await
    .expect("assertions hold");
}

#[tokio::test]
async fn installing_again_updates_in_place() {
    let first = zip("cities1000.txt", &[ISTANBUL, BERLIN]);
    let server = serve("cities1000.zip", first).await;
    let app = app_for(&server).await;

    let report = install(&app, 1000).await.expect("the install succeeds");

    assert_eq!(report.cities, 2);
    assert_eq!(report.lines, 2);
    assert_eq!(report.dataset, 1000);
    assert!(report.bytes > 0);
    assert_eq!(report.malformed, 0);

    // A newer file: Istanbul's population changed and a village appeared.
    server.reset().await;
    let changed = ISTANBUL.replace("15701602", "16000000");
    Mock::given(method("GET"))
        .and(path("/cities1000.zip"))
        .respond_with(
            ResponseTemplate::new(200).set_body_bytes(zip("cities1000.txt", &[&changed, BERLIN, NEW_VILLAGE])),
        )
        .mount(&server)
        .await;

    let report = install(&app, 1000).await.expect("the second install succeeds");

    assert_eq!(report.lines, 3);
    assert_eq!(city_count(&app).await, 3);

    app.scope(async || {
        let istanbul = WorldCity::query()
            .filter(WorldCity::geoname_id.eq(745_044_i64))
            .first()
            .await?
            .expect("Istanbul exists");

        assert_eq!(istanbul.population, 16_000_000);

        Ok::<_, laravel::Error>(())
    })
    .await
    .expect("assertions hold");
}

#[tokio::test]
async fn the_500_dataset_uses_its_own_file() {
    let server = serve("cities500.zip", zip("cities500.txt", &[ISTANBUL])).await;
    let app = app_for(&server).await;

    app.command("world:install --cities=500")
        .await
        .assert_successful()
        .assert_error_output_contains("Installed 1 cities from cities500.zip");
}

#[tokio::test]
async fn an_unsupported_dataset_is_refused_before_any_request() {
    let server = MockServer::start().await;
    let app = app_for(&server).await;

    app.command("world:install --cities=42")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Unsupported dataset [42]");

    assert!(
        server
            .received_requests()
            .await
            .expect("requests are recorded")
            .is_empty()
    );
    assert_eq!(install(&app, 7).await, Err(InstallError::UnsupportedDataset(7)));
}

#[tokio::test]
async fn a_server_error_fails_without_writing() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;

    let app = app_for(&server).await;

    assert_eq!(install(&app, 1000).await, Err(InstallError::Status(503)));
    assert_eq!(city_count(&app).await, 0);

    app.command("world:install")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("the server answered 503");
}

#[tokio::test]
async fn a_download_that_is_not_a_zip_is_refused() {
    let server = serve("cities1000.zip", b"<html>Not found</html>".to_vec()).await;
    let app = app_for(&server).await;

    assert_eq!(install(&app, 1000).await, Err(InstallError::NotAZip));
    assert_eq!(city_count(&app).await, 0);
}

#[tokio::test]
async fn a_zip_without_the_expected_file_is_refused() {
    let server = serve("cities1000.zip", zip("readme.txt", &["hello"])).await;
    let app = app_for(&server).await;

    assert_eq!(
        install(&app, 1000).await,
        Err(InstallError::MissingEntry("cities1000.txt".to_owned()))
    );
    assert_eq!(city_count(&app).await, 0);
}

#[tokio::test]
async fn a_file_in_another_format_is_refused_before_anything_is_written() {
    let server = serve(
        "cities1000.zip",
        zip("cities1000.txt", &["id,name,lat,lon", "1,Somewhere,1.0,2.0"]),
    )
    .await;
    let app = app_for(&server).await;
    let error = install(&app, 1000).await.expect_err("the format is wrong");

    assert!(matches!(error, InstallError::NotGeoNames(_)), "{error:?}");
    assert_eq!(city_count(&app).await, 0);
}

#[tokio::test]
async fn a_file_with_too_many_malformed_lines_is_refused() {
    let mut lines = vec![ISTANBUL.to_owned()];

    for index in 0..200 {
        lines.push(format!("{index}\tbroken"));
    }

    let borrowed: Vec<&str> = lines.iter().map(String::as_str).collect();
    let server = serve("cities1000.zip", zip("cities1000.txt", &borrowed)).await;
    let app = app_for(&server).await;
    let error = install(&app, 1000).await.expect_err("most lines are broken");

    assert!(matches!(error, InstallError::TooManyBadLines { .. }), "{error:?}");
}

#[tokio::test]
async fn a_download_over_the_limit_is_refused() {
    // The limit is 1 MB in these tests. A zip of random-looking data that does not compress is bigger.
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let noise: Vec<u8> = (0..1_600_000)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));

    writer
        .start_file("cities1000.txt", zip::write::SimpleFileOptions::default())
        .expect("entry starts");
    writer.write_all(&noise).expect("entry is written");

    let server = serve("cities1000.zip", writer.finish().expect("zip finishes").into_inner()).await;
    let app = app_for(&server).await;

    assert_eq!(install(&app, 1000).await, Err(InstallError::TooLarge(1)));
    assert_eq!(city_count(&app).await, 0);
}

#[tokio::test]
async fn an_unpacked_file_over_the_limit_is_refused() {
    // 1 MB download limit, 30 MB unpacked limit. Zeros compress to almost nothing.
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));

    writer
        .start_file("cities1000.txt", zip::write::SimpleFileOptions::default())
        .expect("entry starts");
    writer.write_all(ISTANBUL.as_bytes()).expect("entry is written");
    writer.write_all(b"\n").expect("entry is written");

    let padding = vec![b'\n'; 1024 * 1024];

    for _ in 0..32 {
        writer.write_all(&padding).expect("entry is written");
    }

    let bytes = writer.finish().expect("zip finishes").into_inner();

    assert!(bytes.len() < 1024 * 1024, "the fixture must download under the limit");

    let server = serve("cities1000.zip", bytes).await;
    let app = app_for(&server).await;
    let error = install(&app, 1000).await.expect_err("the unpacked file is too big");

    assert!(matches!(error, InstallError::TooLarge(_)), "{error:?}");
}

#[tokio::test]
async fn the_temporary_file_is_removed() {
    let server = serve("cities1000.zip", zip("cities1000.txt", &[ISTANBUL])).await;
    let app = app_for(&server).await;
    let before = temp_files();

    install(&app, 1000).await.expect("the install succeeds");

    let leftovers: Vec<_> = temp_files().into_iter().filter(|name| !before.contains(name)).collect();

    assert!(leftovers.is_empty(), "{leftovers:?}");
}

fn temp_files() -> Vec<String> {
    let prefix = format!("laravel-world-{}-", std::process::id());

    std::fs::read_dir(std::env::temp_dir())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with(&prefix))
                .collect()
        })
        .unwrap_or_default()
}
