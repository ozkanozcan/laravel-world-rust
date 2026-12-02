use std::fmt;
use std::str::FromStr;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

/// Where the JSON routes read cities from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CitiesSource {
    /// The data compiled into the crate (cities of 15000 people or more). No database needed.
    #[default]
    Embedded,
    /// The `cities` table, filled by `world:seed` or `world:install`. Needs the `database` feature.
    Database,
}

impl CitiesSource {
    /// The value of `WORLD_CITIES_SOURCE`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Embedded => "embedded",
            Self::Database => "database",
        }
    }
}

impl fmt::Display for CitiesSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The value of `WORLD_CITIES_SOURCE` was not `embedded` or `database`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Unknown cities source [{0}]. Use embedded or database.")]
pub struct UnknownCitiesSource(pub String);

impl FromStr for CitiesSource {
    type Err = UnknownCitiesSource;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "embedded" => Ok(Self::Embedded),
            "database" | "db" => Ok(Self::Database),
            _ => Err(UnknownCitiesSource(value.to_owned())),
        }
    }
}

/// The `world` configuration section, read from the environment.
///
/// Override single fields in `src/app.rs` with `config.section_mut::<WorldConfig>().locale = "tr".into()`.
#[derive(Debug, Clone, Section)]
pub struct WorldConfig {
    /// The default locale of country names in the JSON routes and `WorldService`: a CLDR language code such as `en`,
    /// `tr` or `de` (see [`crate::LOCALES`]). A request can override it with `?locale=`.
    #[env("WORLD_LOCALE", default = "en")]
    pub locale: String,
    /// Where the JSON routes read cities from: `embedded` (the cities compiled into the crate) or `database` (the
    /// `cities` table, for example after `world:install --cities=500`).
    #[env("WORLD_CITIES_SOURCE", default = CitiesSource::Embedded)]
    pub cities_source: CitiesSource,
    /// The directory URL `world:install` downloads `cities1000.zip` and friends from. Change it for a mirror or a test.
    #[env("WORLD_GEONAMES_URL", default = "https://download.geonames.org/export/dump")]
    pub geonames_url: String,
    /// Request timeout of `world:install`.
    #[env("WORLD_INSTALL_TIMEOUT", seconds, default = 900)]
    pub install_timeout: ExactDuration,
    /// The largest download `world:install` accepts, in megabytes. The biggest GeoNames file, `cities500.zip`, is about
    /// 14 MB. The unpacked file may be at most 30 times this.
    #[env("WORLD_INSTALL_MAX_MB", default = 64)]
    pub install_max_mb: u64,
}
