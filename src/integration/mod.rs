//! The Laravel Rust integration, behind the `laravel` feature (and `database` for the tables and commands).
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::world`], [`crate::country`] and the rest) never depends on it.

mod config;
mod provider;
mod routes;
mod service;

#[cfg(feature = "database")]
mod commands;
#[cfg(feature = "database")]
mod install;
#[cfg(feature = "database")]
mod models;
#[cfg(feature = "database")]
mod seed;

pub use config::{CitiesSource, UnknownCitiesSource, WorldConfig};
pub use provider::WorldServiceProvider;
pub use routes::{ListQuery, routes, routes_with_prefix};
pub use service::{CityItem, CountryItem, StateItem, WorldService};

#[cfg(feature = "database")]
pub use commands::{world_install, world_seed};
#[cfg(feature = "database")]
pub use install::{InstallError, InstallReport, install_cities};
#[cfg(feature = "database")]
pub use models::{WorldCity, WorldCountry, WorldState};
#[cfg(feature = "database")]
pub use seed::{SeedReport, seed};
