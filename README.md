# laravel-world

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

World location data for [Laravel Rust](https://laravel.com/rust): countries, states and cities with localized names,
code and name lookups, a nearest-city search, database seeding and JSON routes for dependent dropdowns. This crate is
the Rust counterpart of the PHP packages `nnjeim/world` (tables, seeders, routes) and `rinvex/countries` (country
objects: `country('tr')`, calling codes, flags, divisions).

> **Beta.** Laravel Rust is pre-1.0 and its API still changes. This crate follows it closely and may need updates
> between framework releases.

- **250 countries** with alpha-2, alpha-3 and numeric codes, capital, continent, currency, phone code, top-level domain,
  languages, time zones, population, area, a flag emoji, and names in **24 languages** (Türkiye in Turkish, Almanya for
  Germany, and so on).
- **3865 states** (GeoNames first-level divisions): the 81 provinces of Turkey, the 50 states of the US, ...
- **34256 cities** of 15000 people or more, and every capital, with coordinates, population and time zone.
- Everything is compiled into the crate (about 1 MB compressed, decoded on first use). No download, no migration needed
  to use it.
- Lookups by code or name (case and accent insensitive: `"turkiye"` finds Türkiye), states of a country, cities of a
  state, city search by prefix, nearest city to a latitude and longitude.
- Optional database tables, `world:seed`, and `world:install` to fetch the larger GeoNames city lists (500 or 1000
  inhabitants and up) into your own database at run time.

## Installation

```shell
cargo add laravel-world
```

Without Laravel Rust (the core only, no framework and no async runtime):

```shell
cargo add laravel-world --no-default-features
```

Register the provider in `src/app.rs`:

```rust
Application::configure().with_providers(|providers| {
    providers.add(laravel_world::WorldServiceProvider);
})
```

The provider registers the `world` config section, the `WorldService` singleton, the migrations and the two commands.
Create the tables and fill them:

```shell
laravel migrate
laravel world:seed
```

The database part needs a backend: the default `sqlite` feature, or `postgres` / `mysql` with
`default-features = false` (see Feature flags).

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `WORLD_LOCALE` | `en` | Default locale of country names in `WorldService` and the JSON routes (checked at boot). |
| `WORLD_CITIES_SOURCE` | `embedded` | Where the JSON routes read cities from: `embedded` (compiled in) or `database` (the `cities` table). |
| `WORLD_GEONAMES_URL` | `https://download.geonames.org/export/dump` | Directory `world:install` downloads from. For a mirror or a test. |
| `WORLD_INSTALL_TIMEOUT` | `900` | Seconds before `world:install` gives up on a request. |
| `WORLD_INSTALL_MAX_MB` | `64` | Largest download accepted; the unpacked file may be 30 times this. |

## Usage without Laravel

```rust
use laravel_world::{country, country_by_name, nearest_city, search_cities, state_by_name, states};

let turkey = country("tr").unwrap();              // by alpha-2, alpha-3 or numeric code
assert_eq!(turkey.alpha3, "TUR");
assert_eq!(turkey.name_in("tr"), "Türkiye");
assert_eq!(turkey.flag, "🇹🇷");
assert_eq!(turkey.currency_code.as_deref(), Some("TRY"));

assert_eq!(country_by_name("almanya").unwrap().alpha2, "DE");   // any locale, accents and case ignored

assert_eq!(states("TR").len(), 81);
let istanbul = state_by_name("TR", "istanbul").unwrap();
assert_eq!(istanbul.code, "34");                  // the GeoNames admin1 code (not ISO 3166-2)
let cities = istanbul.cities();                   // the cities of the state

let found = search_cities("izm", 5);              // prefix search, biggest first
let (city, km) = nearest_city(41.0, 29.0).unwrap();
println!("{} is {km:.1} km away", city.name);
```

`laravel_world::world()` gives the whole data set (`World`) for lists and custom filtering: `countries()`,
`all_states()`, `all_cities()`, `search_countries`, `cities_named`, `nearest_cities`.

The locale of `name_in` is a CLDR language code: `en`, `tr`, `de`, `fr`, `es`, `it`, `pt`, `nl`, `ru`, `ar`, `zh`, `ja`,
`ko`, `pl`, `sv`, `id`, `hi`, `uk`, `cs`, `el`, `fa`, `he`, `vi`, `da`. Tags such as `tr_TR` and `pt-BR` are cut to the
language, and a missing name falls back to English.

## Usage with Laravel

Resolve the service anywhere (`laravel::resolve::<WorldService>().await?` or `Inject<WorldService>`):

```rust
let countries = service.countries(Some("tr"), Some("alm"));   // [{ code: "DE", name: "Almanya", flag: "🇩🇪", .. }]
let states = service.states("TR");                            // Some(81 states), None for an unknown country
let cities = service.cities("TR", Some("34"), &ListQuery::default()).await?;
```

### JSON routes for dependent dropdowns

Place the routes in your routing:

```rust
.with_routing(|routing, _| {
    routing.web(|route| laravel_world::routes(route)); // or routes_with_prefix(route, "/api/geo")
})
```

`routing.api(..)` works too; the framework then adds its own API prefix in front of `/world`.

| Route | Returns |
| --- | --- |
| `GET /world/countries?locale=tr&q=alm` | Countries: `code`, `alpha3`, `name`, `flag`, `phone_code`, `continent`. |
| `GET /world/countries/{country}/states` | States: `code`, `name`. `{country}` is alpha-2, alpha-3 or numeric. |
| `GET /world/countries/{country}/cities?q=ist&limit=20` | Cities of a country: `id`, `name`, `state`, `latitude`, `longitude`, `population`, `timezone`. |
| `GET /world/countries/{country}/states/{state}/cities` | Cities of a state (the admin1 code). |

An unknown country or state is a `404`. `limit` defaults to 500 and is capped at 5000. With
`WORLD_CITIES_SOURCE=database` the cities come from the `cities` table, so they include what `world:install` added; the
prefix filter then matches the name or ASCII name as the database compares text.

### Database tables

`laravel migrate` creates `countries`, `states` and `cities` (rename your own tables first if they use these names).
Countries and states reference each other by code, not by id: `states.country_code` is `countries.alpha2`, and
`cities.country_code` / `cities.state_code` are `countries.alpha2` and `states.code`. The models are `WorldCountry`,
`WorldState` and `WorldCity`.

```shell
laravel world:seed                 # the embedded 250 countries, 3865 states and 34256 cities
laravel world:seed --skip-cities   # countries and states only
laravel world:install --cities=1000   # download cities1000.zip (places of 1000 people and up) into the cities table
laravel world:install --cities=500    # cities500.zip
```

Both commands upsert by natural key (`alpha2`; `country_code` with `code`; `geoname_id`), so running them again updates
rows in place and never touches rows you added.

`world:install` downloads from GeoNames onto your server at run time, and this crate does not redistribute that data. The
download goes to a temporary file with a size limit (`WORLD_INSTALL_MAX_MB`), must be a zip holding `cities1000.txt`, is
read line by line and upserted in batches of 500, and is refused when the first line is not a GeoNames city line or more
than one line in 20 is malformed. Supported lists: 500, 1000, 5000 and 15000. Because of the attribution requirement of
the GeoNames license, show the notice in "Data and licenses" wherever you publish the data.

## Feature flags

| Feature | Default | Adds |
| --- | --- | --- |
| `laravel` | yes | `WorldServiceProvider`, `WorldConfig`, `WorldService`, the JSON routes. Works without a database. |
| `database` | yes | Tables, models, migrations, `world:seed`, `world:install`, the `database` cities source. Enables `laravel-rust/database` (no backend), a pure Rust zip reader and `reqwest`. |
| `sqlite` | yes | `database` on the SQLite backend of `laravel-rust`. |
| `postgres` | no | `database` on the PostgreSQL backend. |
| `mysql` | no | `database` on the MySQL backend. |

`laravel-rust` 0.1.4 does not compile its `database` feature without a backend, so one of `sqlite` (default), `postgres` or
`mysql` must be on, or you enable a backend on `laravel-rust` yourself. For a PostgreSQL application:

```toml
laravel-world = { version = "0.1", default-features = false, features = ["laravel", "postgres"] }
```

(`database-postgres` and `database-mysql` still work as aliases.) With neither `database` nor a backend you still get
`WorldService` and the JSON routes from the embedded data.

`--no-default-features` is the framework-free core (`miniz_oxide`, `unicode-normalization`, `serde`, `thiserror`; no C
libraries).

## What is not included

- Alternate city names (a city is found by its name and its ASCII name), and cities below 15000 people unless you run
  `world:install`.
- ISO 3166-2 subdivision codes: states use GeoNames admin1 codes.
- Native country names (the endonym); there are CLDR names in the 24 listed languages.
- Time zone lists per country come from the cities in the data (the most populated zone first), not from an official
  table, and GeoNames has a few miscoded cities.

## Testing

```shell
cargo test
```

The data integrity tests decode all embedded data; the database tests use the framework's in-memory SQLite; the
`world:install` tests serve a tiny fixture zip from wiremock, so nothing touches the network.

## Regenerating the data

`tools/generate.py` (not part of the published crate) downloads the sources into a directory of your choice, filters
and normalizes them and rewrites `data/` and `data/VERSION`:

```shell
python3 -I tools/generate.py --raw-dir /path/to/raw
```

Downloads are capped in size and only parsed, never executed. `--offline` reuses the files already in the directory.

## Data and licenses

Geographic data supplied by GeoNames (https://www.geonames.org), licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/); modified (filtered and reformatted). Localized country names from the Unicode CLDR, Copyright Unicode, Inc., Unicode License V3 (https://www.unicode.org/license.txt).

The code is MIT. The `NOTICE` file carries the full notices and describes the changes to the data. Data downloaded by
`world:install` stays under the GeoNames license.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-world-rust): I reply within one working day.

## License

MIT, see [LICENSE](LICENSE). Data licenses: see "Data and licenses" and [NOTICE](NOTICE).
