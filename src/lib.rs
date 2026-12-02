//! World location data for [Laravel Rust](https://laravel.com/rust): countries, states and cities with localized
//! names, lookups and a nearest-city search. The counterpart of the PHP packages `nnjeim/world` and
//! `rinvex/countries`.
//!
//! The data is compiled into the crate (about 1 MB, compressed), so there is nothing to download or migrate to start
//! using it:
//!
//! - **Countries**: 252 ISO 3166 entries with alpha-2/3 and numeric codes, capital, continent, currency, phone code,
//!   top-level domain, languages, time zones, population, area, a flag emoji, and names in 24 languages.
//! - **States**: the 3865 first-level subdivisions of GeoNames (admin1), such as the 81 provinces of Turkey.
//! - **Cities**: the 34256 places of 15000 people or more, and every capital, with coordinates, population and time
//!   zone.
//!
//! The crate has two layers:
//!
//! - The **core** ([`Country`], [`State`], [`City`], [`World`] and the free functions) does not depend on any framework
//!   and compiles with `--no-default-features`.
//! - The **`laravel` feature** adds the service provider, the `world` config section, the JSON routes for dependent
//!   dropdowns, and with the **`database`** feature the tables, the `world:seed` command and `world:install`, which
//!   downloads the larger GeoNames city lists into your database. See [`integration`].
//!
//! ```
//! use laravel_world::{country, country_by_name, nearest_city, states};
//!
//! let turkey = country("tr").unwrap();
//! assert_eq!(turkey.alpha3, "TUR");
//! assert_eq!(turkey.name_in("tr"), "Türkiye");
//! assert_eq!(country_by_name("almanya").unwrap().alpha2, "DE");
//! assert_eq!(states("TR").len(), 81);
//!
//! let (city, km) = nearest_city(41.0, 29.0).unwrap();
//! assert_eq!(city.name, "Üsküdar");
//! assert!(km < 10.0);
//! ```
//!
//! # Data and licenses
//!
//! Geographic data supplied by GeoNames (<https://www.geonames.org>), licensed under CC BY 4.0
//! (<https://creativecommons.org/licenses/by/4.0/>); modified (filtered and reformatted). Localized country names
//! from the Unicode CLDR, Copyright Unicode, Inc., Unicode License V3 (<https://www.unicode.org/license.txt>). The code
//! is MIT. See the `NOTICE` file.

mod error;
pub mod geonames;
mod model;
mod text;
mod world;

#[cfg(feature = "laravel")]
pub mod integration;

pub use error::{Error, ParseError, Result};
pub use model::{City, Continent, Country, State, flag_emoji};
pub use text::fold;
pub use world::{World, data_version, world};

#[cfg(feature = "laravel")]
pub use integration::{
    CitiesSource, CityItem, CountryItem, ListQuery, StateItem, WorldConfig, WorldService, WorldServiceProvider, routes,
    routes_with_prefix,
};
#[cfg(feature = "database")]
pub use integration::{InstallError, InstallReport, WorldCity, WorldCountry, WorldState, install_cities, seed};

/// The locale codes of the localized country names, `"en"` first.
pub const LOCALES: [&str; 24] = [
    "en", "tr", "de", "fr", "es", "it", "pt", "nl", "ru", "ar", "zh", "ja", "ko", "pl", "sv", "id", "hi", "uk", "cs",
    "el", "fa", "he", "vi", "da",
];

/// The language part of a locale: `"tr_TR"`, `"tr-TR"` and `"TR"` style tags are cut at the first `_` or `-` and
/// lowercased (`"pt_BR"` is `"pt"`, `"zh-Hans"` is `"zh"`).
#[must_use]
pub fn language_of(locale: &str) -> String {
    locale
        .trim()
        .split(['_', '-'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The great-circle distance in kilometres between two points in degrees (haversine, mean Earth radius 6371.0088 km).
///
/// ```
/// let km = laravel_world::haversine_km(41.0082, 28.9784, 39.9334, 32.8597);
/// assert!((km - 350.0).abs() < 5.0);
/// ```
#[must_use]
pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0088;

    let (phi1, phi2) = (lat1.to_radians(), lat2.to_radians());
    let delta_phi = (lat2 - lat1).to_radians();
    let delta_lambda = (lon2 - lon1).to_radians();
    let a = (delta_phi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (delta_lambda / 2.0).sin().powi(2);

    2.0 * EARTH_RADIUS_KM * a.sqrt().min(1.0).asin()
}

/// Every country, ordered by alpha-2 code.
#[must_use]
pub fn countries() -> &'static [Country] {
    world().countries()
}

/// A country by ISO code: alpha-2, alpha-3 or numeric, case insensitive.
#[must_use]
pub fn country(code: &str) -> Option<&'static Country> {
    world().country(code)
}

/// A country by name in any locale, case and accent insensitive.
#[must_use]
pub fn country_by_name(name: &str) -> Option<&'static Country> {
    world().country_by_name(name)
}

/// A country by code, then by name.
#[must_use]
pub fn find_country(query: &str) -> Option<&'static Country> {
    world().find_country(query)
}

/// Countries by name prefix, at most `limit`. See [`World::search_countries`].
#[must_use]
pub fn search_countries(query: &str, limit: usize) -> Vec<&'static Country> {
    world().search_countries(query, limit)
}

/// The states of a country.
#[must_use]
pub fn states(country: &str) -> &'static [State] {
    world().states(country)
}

/// A state by GeoNames admin1 code.
#[must_use]
pub fn state(country: &str, code: &str) -> Option<&'static State> {
    world().state(country, code)
}

/// A state by name, case and accent insensitive.
#[must_use]
pub fn state_by_name(country: &str, name: &str) -> Option<&'static State> {
    world().state_by_name(country, name)
}

/// The cities of a country.
#[must_use]
pub fn cities_in_country(country: &str) -> &'static [City] {
    world().cities_in_country(country)
}

/// The cities of a state.
#[must_use]
pub fn cities_in_state(country: &str, state: &str) -> &'static [City] {
    world().cities_in_state(country, state)
}

/// A city by GeoNames id.
#[must_use]
pub fn city(geoname_id: u32) -> Option<&'static City> {
    world().city(geoname_id)
}

/// Cities by name prefix, the most populated first. See [`World::search_cities`].
#[must_use]
pub fn search_cities(prefix: &str, limit: usize) -> Vec<&'static City> {
    world().search_cities(prefix, limit)
}

/// Cities with exactly this name.
#[must_use]
pub fn cities_named(name: &str) -> Vec<&'static City> {
    world().cities_named(name)
}

/// The city nearest to a point and its distance in kilometres.
#[must_use]
pub fn nearest_city(latitude: f64, longitude: f64) -> Option<(&'static City, f64)> {
    world().nearest_city(latitude, longitude)
}

/// The `limit` nearest cities, closest first. See [`World::nearest_cities`].
#[must_use]
pub fn nearest_cities(latitude: f64, longitude: f64, limit: usize) -> Vec<(&'static City, f64)> {
    world().nearest_cities(latitude, longitude, limit)
}
