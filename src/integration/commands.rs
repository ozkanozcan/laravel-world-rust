use ::laravel::console::{Console, command};
use ::laravel::container::Inject;

use crate::integration::install::{DATASETS, InstallError, install_cities};
use crate::integration::seed::seed;
use crate::integration::service::WorldService;

/// Write the embedded countries, states and cities into the database.
#[command("world:seed")]
pub async fn world_seed(
    /// Only seed countries and states, not the 34 thousand cities.
    #[arg(long)]
    skip_cities: bool,
    console: &mut Console,
) -> ::laravel::Result<u8> {
    console.info("Seeding the world data...");

    match seed(!skip_cities).await {
        Ok(report) => {
            console.success(format!(
                "Seeded {} countries, {} states and {} cities.",
                report.countries, report.states, report.cities
            ));

            Ok(0)
        }
        Err(error) => {
            console.error(format!("Seeding failed: {error}. Did you run the migrations?"));

            Ok(1)
        }
    }
}

/// Download a larger GeoNames city list (cities500, cities1000, cities5000 or cities15000) into the database.
#[command("world:install")]
pub async fn world_install(
    /// The list to install: 500, 1000, 5000 or 15000 (places of at least that many people).
    #[arg(long, default_value_t = 1000)]
    cities: u32,
    console: &mut Console,
    service: Inject<WorldService>,
) -> ::laravel::Result<u8> {
    if !DATASETS.contains(&cities) {
        console.error(InstallError::UnsupportedDataset(cities).to_string());

        return Ok(1);
    }

    console.info("Seeding countries and states...");

    if let Err(error) = seed(false).await {
        console.error(format!("Seeding failed: {error}. Did you run the migrations?"));

        return Ok(1);
    }

    console.info(format!(
        "Downloading cities{cities}.zip from {} ...",
        service.config().geonames_url
    ));

    match install_cities(service.config(), cities).await {
        Ok(report) => {
            console.success(format!(
                "Installed {} cities from cities{}.zip ({} bytes). Skipped {} malformed and {} of unknown countries.",
                report.cities, report.dataset, report.bytes, report.malformed, report.unknown_country
            ));
            console.line("Geographic data supplied by GeoNames (https://www.geonames.org), CC BY 4.0.");

            Ok(0)
        }
        Err(error) => {
            console.error(error.to_string());

            Ok(1)
        }
    }
}
