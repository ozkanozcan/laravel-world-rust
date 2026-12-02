use ::laravel::model::model;

use crate::integration::service::CityItem;

/// A row of the `countries` table, created by the package's migration and filled by `world:seed`.
#[model(table = "countries")]
pub struct WorldCountry {
    pub id: i64,
    /// ISO 3166-1 alpha-2 code.
    pub alpha2: String,
    /// ISO 3166-1 alpha-3 code.
    pub alpha3: String,
    /// ISO 3166-1 numeric code, `0` for Kosovo.
    pub numeric: i64,
    /// The English name as GeoNames writes it.
    pub name: String,
    /// A JSON object of localized names by locale.
    pub names: String,
    pub capital: Option<String>,
    /// The GeoNames continent code.
    pub continent: Option<String>,
    pub currency_code: Option<String>,
    pub currency_name: Option<String>,
    /// The dialing code without `+`.
    pub phone_code: Option<String>,
    pub tld: Option<String>,
    /// A JSON array of language tags.
    pub languages: String,
    /// A JSON array of IANA time zones.
    pub timezones: String,
    #[default]
    pub population: u64,
    #[default]
    pub area: f64,
    #[default]
    pub geoname_id: i64,
    pub postal_code_format: Option<String>,
    /// The flag emoji.
    pub flag: String,
}

/// A row of the `states` table.
#[model(table = "states")]
pub struct WorldState {
    pub id: i64,
    /// The alpha-2 code of the country.
    pub country_code: String,
    /// The GeoNames admin1 code.
    pub code: String,
    pub name: String,
    pub ascii_name: String,
    #[default]
    pub geoname_id: i64,
}

/// A row of the `cities` table.
#[model(table = "cities")]
pub struct WorldCity {
    pub id: i64,
    pub geoname_id: i64,
    pub name: String,
    pub ascii_name: String,
    pub latitude: f64,
    pub longitude: f64,
    #[default]
    pub population: u64,
    /// The alpha-2 code of the country.
    pub country_code: String,
    /// The GeoNames admin1 code of the state.
    pub state_code: Option<String>,
    pub feature_code: String,
    pub timezone: Option<String>,
}

/// The cities of a country (and state) from the `cities` table. `None` when the state has no row in `states`.
///
/// `prefix` matches the start of the name or the ASCII name. The database decides case sensitivity (SQLite and MySQL
/// ignore ASCII case by default); accents are not folded, the ASCII name is what makes `"Istanbul"` match `"İstanbul"`.
pub(crate) async fn cities(
    country: &str,
    state: Option<&str>,
    prefix: &str,
    limit: usize,
) -> ::laravel::Result<Option<Vec<CityItem>>> {
    if let Some(state) = state
        && WorldState::query()
            .filter(WorldState::country_code.eq(country) & WorldState::code.eq(state))
            .first()
            .await?
            .is_none()
    {
        return Ok(None);
    }

    let mut query = WorldCity::query().filter(WorldCity::country_code.eq(country));

    if let Some(state) = state {
        query = query.filter(WorldCity::state_code.eq(state));
    }

    if !prefix.is_empty() {
        query = query.filter(WorldCity::name.starts_with(prefix) | WorldCity::ascii_name.starts_with(prefix));
    }

    let rows = query
        .order_by(WorldCity::name.asc())
        .order_by(WorldCity::id.asc())
        .limit(limit as u64)
        .get()
        .await?;

    Ok(Some(
        rows.into_iter()
            .map(|city| CityItem {
                id: u32::try_from(city.geoname_id).unwrap_or_default(),
                name: city.name,
                state: city.state_code,
                latitude: city.latitude,
                longitude: city.longitude,
                population: city.population,
                timezone: city.timezone,
            })
            .collect(),
    ))
}
