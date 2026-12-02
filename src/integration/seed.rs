use ::laravel::db::{self, Values};

use crate::model::City;
use crate::world;

/// How many rows one `INSERT` carries. SQLite allows 32766 bound values; a city row binds 10.
pub(crate) const BATCH: usize = 500;

/// How many rows [`seed`] wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeedReport {
    /// Countries inserted or updated.
    pub countries: u64,
    /// States inserted or updated.
    pub states: u64,
    /// Cities inserted or updated.
    pub cities: u64,
}

/// Write the embedded data into the `countries`, `states` and (when `with_cities`) `cities` tables.
///
/// Rows are upserted by their natural keys (`alpha2`; `country_code` and `code`; `geoname_id`), so running it again
/// updates rows in place and keeps the ids. Rows you added yourself are never touched. Needs an application scope
/// and the tables of `laravel migrate`.
///
/// # Errors
/// Fails when a query fails, for example because the tables do not exist yet.
pub async fn seed(with_cities: bool) -> ::laravel::Result<SeedReport> {
    let world = world();
    let mut report = SeedReport::default();

    for chunk in world.countries().chunks(BATCH) {
        let rows: Vec<Values> = chunk
            .iter()
            .map(|country| {
                Values::new()
                    .set("alpha2", country.alpha2.as_str())
                    .set("alpha3", country.alpha3.as_str())
                    .set("numeric", i64::from(country.numeric))
                    .set("name", country.name.as_str())
                    .set(
                        "names",
                        serde_json::to_string(&country.names).unwrap_or_else(|_| "{}".to_owned()),
                    )
                    .set("capital", country.capital.clone())
                    .set(
                        "continent",
                        country.continent.map(|continent| continent.code().to_owned()),
                    )
                    .set("currency_code", country.currency_code.clone())
                    .set("currency_name", country.currency_name.clone())
                    .set("phone_code", country.phone_code.clone())
                    .set("tld", country.tld.clone())
                    .set(
                        "languages",
                        serde_json::to_string(&country.languages).unwrap_or_else(|_| "[]".to_owned()),
                    )
                    .set(
                        "timezones",
                        serde_json::to_string(&country.timezones).unwrap_or_else(|_| "[]".to_owned()),
                    )
                    .set("population", country.population)
                    .set("area", country.area)
                    .set("geoname_id", i64::from(country.geoname_id))
                    .set("postal_code_format", country.postal_code_format.clone())
                    .set("flag", country.flag.as_str())
            })
            .collect();

        report.countries += db::table("countries")
            .upsert(
                rows,
                ["alpha2"],
                [
                    "alpha3",
                    "numeric",
                    "name",
                    "names",
                    "capital",
                    "continent",
                    "currency_code",
                    "currency_name",
                    "phone_code",
                    "tld",
                    "languages",
                    "timezones",
                    "population",
                    "area",
                    "geoname_id",
                    "postal_code_format",
                    "flag",
                ],
            )
            .await?;
    }

    for chunk in world.all_states().chunks(BATCH) {
        let rows: Vec<Values> = chunk
            .iter()
            .map(|state| {
                Values::new()
                    .set("country_code", state.country.as_str())
                    .set("code", state.code.as_str())
                    .set("name", state.name.as_str())
                    .set("ascii_name", state.ascii_name.as_str())
                    .set("geoname_id", i64::from(state.geoname_id))
            })
            .collect();

        report.states += db::table("states")
            .upsert(rows, ["country_code", "code"], ["name", "ascii_name", "geoname_id"])
            .await?;
    }

    if with_cities {
        for chunk in world.all_cities().chunks(BATCH) {
            report.cities += upsert_cities(chunk).await?;
        }
    }

    Ok(report)
}

/// Upsert cities by `geoname_id`.
pub(crate) async fn upsert_cities(cities: &[City]) -> ::laravel::Result<u64> {
    let rows: Vec<Values> = cities
        .iter()
        .map(|city| {
            Values::new()
                .set("geoname_id", i64::from(city.geoname_id))
                .set("name", city.name.as_str())
                .set("ascii_name", city.ascii_name.as_str())
                .set("latitude", city.latitude)
                .set("longitude", city.longitude)
                .set("population", city.population)
                .set("country_code", city.country.as_str())
                .set("state_code", city.state_code.clone())
                .set("feature_code", city.feature_code.as_str())
                .set("timezone", city.timezone.clone())
        })
        .collect();

    db::table("cities")
        .upsert(
            rows,
            ["geoname_id"],
            [
                "name",
                "ascii_name",
                "latitude",
                "longitude",
                "population",
                "country_code",
                "state_code",
                "feature_code",
                "timezone",
            ],
        )
        .await
}
