use serde::Serialize;

use crate::integration::config::{CitiesSource, WorldConfig};
use crate::integration::routes::ListQuery;
use crate::model::{City, Country, State};
use crate::{fold, language_of, world};

/// A country as the JSON routes return it, with the name in the requested locale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CountryItem {
    /// The alpha-2 code.
    pub code: String,
    /// The alpha-3 code.
    pub alpha3: String,
    /// The name in the requested locale.
    pub name: String,
    /// The flag emoji.
    pub flag: String,
    /// The dialing code without `+`.
    pub phone_code: Option<String>,
    /// The continent code (`"EU"`).
    pub continent: Option<String>,
}

/// A state as the JSON routes return it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StateItem {
    /// The GeoNames admin1 code.
    pub code: String,
    /// The name.
    pub name: String,
}

/// A city as the JSON routes return it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CityItem {
    /// The GeoNames id.
    pub id: u32,
    /// The name.
    pub name: String,
    /// The state code, when the city has one.
    pub state: Option<String>,
    /// Latitude.
    pub latitude: f64,
    /// Longitude.
    pub longitude: f64,
    /// Population.
    pub population: u64,
    /// The IANA time zone.
    pub timezone: Option<String>,
}

impl From<&City> for CityItem {
    fn from(city: &City) -> Self {
        Self {
            id: city.geoname_id,
            name: city.name.clone(),
            state: city.state_code.clone(),
            latitude: city.latitude,
            longitude: city.longitude,
            population: city.population,
            timezone: city.timezone.clone(),
        }
    }
}

impl From<&State> for StateItem {
    fn from(state: &State) -> Self {
        Self {
            code: state.code.clone(),
            name: state.name.clone(),
        }
    }
}

/// The default and the most `limit` a list route accepts.
const DEFAULT_LIMIT: usize = 500;
const MAX_LIMIT: usize = 5000;

/// The `WorldService` singleton: the world data seen through the `world` config (default locale, cities source).
///
/// Resolve it with `laravel::resolve::<WorldService>().await?` or `Inject<WorldService>`. The JSON routes in
/// [`routes`](crate::routes) are thin wrappers over it.
#[derive(Debug, Clone)]
pub struct WorldService {
    config: WorldConfig,
}

impl WorldService {
    /// A service for a configuration.
    #[must_use]
    pub fn new(config: WorldConfig) -> Self {
        Self { config }
    }

    /// The configuration.
    #[must_use]
    pub fn config(&self) -> &WorldConfig {
        &self.config
    }

    /// The default locale (`WORLD_LOCALE`), as a bare language code.
    #[must_use]
    pub fn locale(&self) -> String {
        language_of(&self.config.locale)
    }

    fn locale_or_default(&self, locale: Option<&str>) -> String {
        match locale.map(language_of) {
            Some(locale) if !locale.is_empty() => locale,
            _ => self.locale(),
        }
    }

    /// The localized name of a country in the default locale.
    #[must_use]
    pub fn country_name<'a>(&self, country: &'a Country) -> &'a str {
        country.name_in(&self.locale())
    }

    /// A country as the routes return it.
    #[must_use]
    pub fn country_item(&self, country: &Country, locale: Option<&str>) -> CountryItem {
        CountryItem {
            code: country.alpha2.clone(),
            alpha3: country.alpha3.clone(),
            name: country.name_in(&self.locale_or_default(locale)).to_owned(),
            flag: country.flag.clone(),
            phone_code: country.phone_code.clone(),
            continent: country.continent.map(|continent| continent.code().to_owned()),
        }
    }

    /// Every country, or those matching `search`, ordered by name in the locale (accent insensitive).
    #[must_use]
    pub fn countries(&self, locale: Option<&str>, search: Option<&str>) -> Vec<CountryItem> {
        let locale = self.locale_or_default(locale);
        let selected: Vec<&Country> = match search.map(str::trim).filter(|search| !search.is_empty()) {
            Some(search) => world().search_countries(search, usize::MAX),
            None => world().countries().iter().collect(),
        };
        let mut items: Vec<(String, CountryItem)> = selected
            .into_iter()
            .map(|country| {
                let item = self.country_item(country, Some(&locale));

                (fold(&item.name), item)
            })
            .collect();

        items.sort_by(|a, b| a.0.cmp(&b.0));
        items.into_iter().map(|(_, item)| item).collect()
    }

    /// The states of a country, ordered by name. `None` when the country is unknown.
    #[must_use]
    pub fn states(&self, country: &str) -> Option<Vec<StateItem>> {
        let country = world().find_country(country)?;
        let mut items: Vec<(String, StateItem)> = country
            .states()
            .iter()
            .map(|state| (fold(&state.name), StateItem::from(state)))
            .collect();

        items.sort_by(|a, b| a.0.cmp(&b.0));

        Some(items.into_iter().map(|(_, item)| item).collect())
    }

    /// The cities of a country, or of one of its states, ordered by name, filtered by `query.q` (name prefix) and cut
    /// at `query.limit` (500 by default, 5000 at most). `None` when the country (or, from the embedded data, the
    /// state) is unknown.
    ///
    /// # Errors
    /// Fails when the source is the database and the query fails.
    pub async fn cities(
        &self,
        country: &str,
        state: Option<&str>,
        query: &ListQuery,
    ) -> ::laravel::Result<Option<Vec<CityItem>>> {
        let Some(country) = world().find_country(country) else {
            return Ok(None);
        };
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let prefix = query.q.as_deref().map(str::trim).unwrap_or_default();

        match self.config.cities_source {
            CitiesSource::Embedded => {
                if let Some(state) = state
                    && world().state(&country.alpha2, state).is_none()
                {
                    return Ok(None);
                }

                let mut found = world().search_cities_in(&country.alpha2, state, prefix, usize::MAX);

                found.sort_by(|a, b| fold(&a.name).cmp(&fold(&b.name)).then(a.geoname_id.cmp(&b.geoname_id)));
                found.truncate(limit);

                Ok(Some(found.into_iter().map(CityItem::from).collect()))
            }
            #[cfg(feature = "database")]
            CitiesSource::Database => crate::integration::models::cities(&country.alpha2, state, prefix, limit).await,
            #[cfg(not(feature = "database"))]
            CitiesSource::Database => Err(::laravel::Error::msg(
                "WORLD_CITIES_SOURCE=database needs the `database` feature of laravel-world",
            )),
        }
    }
}
