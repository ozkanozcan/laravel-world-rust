use ::laravel::container::Inject;
use ::laravel::http::Json;
use ::laravel::prelude::Query;
use ::laravel::routing::{Params, Router};

use crate::integration::service::{CityItem, CountryItem, StateItem, WorldService};

/// The query string of the list routes. Every field is optional.
#[laravel::query]
#[derive(Default)]
pub struct ListQuery {
    /// The locale of country names (`?locale=tr`); the `WORLD_LOCALE` default when absent.
    pub locale: Option<String>,
    /// Filter: names starting with this text, case and accent insensitive.
    pub q: Option<String>,
    /// At most this many cities (500 by default, 5000 at most).
    pub limit: Option<usize>,
}

/// `GET /world/countries?locale=tr&q=al`
async fn countries(Query(query): Query<ListQuery>, service: Inject<WorldService>) -> Json<Vec<CountryItem>> {
    Json(service.countries(query.locale.as_deref(), query.q.as_deref()))
}

/// `GET /world/countries/{country}/states`
async fn states(
    Params(country): Params<String>,
    service: Inject<WorldService>,
) -> ::laravel::Result<Json<Vec<StateItem>>> {
    match service.states(&country) {
        Some(states) => Ok(Json(states)),
        None => Err(::laravel::abort(404)),
    }
}

/// `GET /world/countries/{country}/cities?q=ist&limit=20`
async fn country_cities(
    Params(country): Params<String>,
    Query(query): Query<ListQuery>,
    service: Inject<WorldService>,
) -> ::laravel::Result<Json<Vec<CityItem>>> {
    match service.cities(&country, None, &query).await? {
        Some(cities) => Ok(Json(cities)),
        None => Err(::laravel::abort(404)),
    }
}

/// `GET /world/countries/{country}/states/{state}/cities`
async fn state_cities(
    Params((country, state)): Params<(String, String)>,
    Query(query): Query<ListQuery>,
    service: Inject<WorldService>,
) -> ::laravel::Result<Json<Vec<CityItem>>> {
    match service.cities(&country, Some(&state), &query).await? {
        Some(cities) => Ok(Json(cities)),
        None => Err(::laravel::abort(404)),
    }
}

/// Register the JSON routes for dependent dropdowns under `/world`:
///
/// | Route | Returns |
/// |---|---|
/// | `GET /world/countries` | countries (`code`, `name`, `flag`, ...), `?locale=` and `?q=` |
/// | `GET /world/countries/{country}/states` | the states of a country (`{country}` is alpha-2, alpha-3 or numeric) |
/// | `GET /world/countries/{country}/cities` | the cities of a country, `?q=` and `?limit=` |
/// | `GET /world/countries/{country}/states/{state}/cities` | the cities of a state (the admin1 code) |
///
/// An unknown country or state is a `404`. Call it from your routes:
///
/// ```ignore
/// .with_routing(|routing, _| {
///     routing.api(|route| laravel_world::routes(route));
/// })
/// ```
pub fn routes(route: &mut Router) {
    routes_with_prefix(route, "/world");
}

/// Like [`routes`] with another prefix, for example `"/api/geo"`.
pub fn routes_with_prefix(route: &mut Router, prefix: &str) {
    route.prefix(prefix).group(|route| {
        route.get("/countries", countries);
        route.get("/countries/{country}/states", states);
        route.get("/countries/{country}/cities", country_cities);
        route.get("/countries/{country}/states/{state}/cities", state_cities);
    });
}
