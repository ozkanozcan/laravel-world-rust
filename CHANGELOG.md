# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.3.2] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.3 to 0.4 (`laravel-rust = ">=0.3, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.3.1] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.3 (`laravel-rust = ">=0.3, <0.5"`). No code
  changes; the package builds and its tests pass on 0.4.

## [0.3.0] - 2026-12-09

### Changed

- Requires Laravel Rust 0.3 (`laravel-rust = "0.3"`), which replaced sqlx with its own database drivers. The
  integration uses the renamed `laravel::db` types (`Transaction`, `Connection`, `Row`). Applications on Laravel
  Rust 0.2 or older stay on the previous release of this package.

## [0.2.0] - 2026-12-05

### Changed

- **Breaking:** the `laravel` feature now requires Laravel Rust 0.2 (`laravel-rust = "0.2"`). Laravel Rust
  0.2 changed how embedded migrations are declared, so this release no longer builds against 0.1. Applications
  on Laravel Rust 0.1 stay on the previous release. The framework-independent core is unchanged.

## [0.1.1] - 2026-12-02

### Changed

- The database backend is now chosen by the application: `database` enables only `laravel-rust/database`, and the new features `sqlite` (default), `postgres` and `mysql` enable the backend. `default-features = false, features = ["laravel", "postgres"]` builds without SQLite. `database-postgres` and `database-mysql` stay as aliases. The crate's tests keep using the in-memory SQLite through a dev-dependency.

## [0.1.0] - 2026-12-02

First release.

### Added

- Embedded data: 250 countries (GeoNames `countryInfo`, names in 24 languages from the Unicode CLDR), 3865 states
  (GeoNames admin1) and 34256 cities (GeoNames `cities15000`), as compressed tab separated files decoded on first use.
- Framework-independent core: `Country`, `State`, `City`, `World`; lookups by ISO code and by name (case and accent
  insensitive), states of a country, cities of a state or country, city search by prefix, nearest city by haversine
  scan, flag emoji from the alpha-2 code, `fold`, `haversine_km` and a GeoNames line parser.
- `laravel` feature: `WorldServiceProvider`, `WorldConfig` (`WORLD_LOCALE`, `WORLD_CITIES_SOURCE`,
  `WORLD_GEONAMES_URL`, `WORLD_INSTALL_TIMEOUT`, `WORLD_INSTALL_MAX_MB`), the `WorldService` singleton and JSON routes for
  country, state and city dropdowns.
- `database` feature: `countries`, `states` and `cities` migrations and models, `world:seed`, and `world:install
  --cities=500|1000|5000|15000`, which downloads a GeoNames list at run time (size limited, format checked, streamed,
  upserted).
- `NOTICE` with the GeoNames (CC BY 4.0) and Unicode License V3 notices, and `tools/generate.py` to regenerate the data.
