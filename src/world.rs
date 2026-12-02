//! The embedded data, decoded once and indexed.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use crate::error::{Error, Result};
use crate::model::{City, Continent, Country, State, flag_emoji};
use crate::text::fold;

const COUNTRIES: &[u8] = include_bytes!("../data/countries.tsv.z");
const NAMES: &[u8] = include_bytes!("../data/names.tsv.z");
const STATES: &[u8] = include_bytes!("../data/states.tsv.z");
const CITIES: &[u8] = include_bytes!("../data/cities.tsv.z");
const VERSION: &str = include_str!("../data/VERSION");

/// The most a decompressed data file may expand to. The largest real one is about 4 MB.
const DECOMPRESS_LIMIT: usize = 64 * 1024 * 1024;

/// The words GeoNames appends to subdivision names. `State::by_name("Bursa")` finds `"Bursa Province"`.
const STATE_SUFFIXES: &[&str] = &[
    " province",
    " region",
    " state",
    " governorate",
    " department",
    " county",
    " district",
    " prefecture",
    " municipality",
    " voivodeship",
];

static WORLD: OnceLock<World> = OnceLock::new();

/// The data set: every country, state and city, with the lookup indexes.
///
/// Decoded on first use and kept for the life of the process (about 20 MB). Get it with [`world`], or use the free
/// functions of the crate, which call it.
#[derive(Debug, Default)]
pub struct World {
    countries: Vec<Country>,
    by_alpha2: HashMap<String, usize>,
    by_alpha3: HashMap<String, usize>,
    by_numeric: HashMap<u16, usize>,
    by_name: HashMap<String, usize>,
    country_keys: Vec<(String, usize)>,
    locales: Vec<String>,
    states: Vec<State>,
    state_ranges: HashMap<String, (usize, usize)>,
    state_names: HashMap<(String, String), usize>,
    cities: Vec<City>,
    city_country_ranges: HashMap<String, (usize, usize)>,
    city_state_ranges: HashMap<(String, String), (usize, usize)>,
    city_keys: Vec<(String, u32)>,
    city_by_id: HashMap<u32, usize>,
    error: Option<Error>,
}

/// The decoded data set. Decodes on the first call.
///
/// If the embedded data were damaged the set is empty and [`World::load_error`] says why; the shipped data decodes
/// (the crate's tests check it).
pub fn world() -> &'static World {
    WORLD.get_or_init(|| match World::decode() {
        Ok(world) => world,
        Err(error) => World {
            error: Some(error),
            ..World::default()
        },
    })
}

/// The `data/VERSION` file: the date of each source and the row counts.
#[must_use]
pub fn data_version() -> &'static str {
    VERSION
}

fn inflate(file: &'static str, bytes: &[u8]) -> Result<String> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, DECOMPRESS_LIMIT)
        .map_err(|_| Error::Decompress { file })?;

    String::from_utf8(raw).map_err(|_| Error::Utf8 { file })
}

fn some(value: &str) -> Option<String> {
    let value = value.trim();

    (!value.is_empty()).then(|| value.to_owned())
}

fn list(value: &str, separator: char) -> Vec<String> {
    value
        .split(separator)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn number<T: std::str::FromStr>(file: &'static str, line: usize, value: &str) -> Result<T> {
    value.trim().parse().map_err(|_| Error::Malformed { file, line })
}

fn columns<'a>(file: &'static str, line_number: usize, line: &'a str, count: usize) -> Result<Vec<&'a str>> {
    let columns: Vec<&str> = line.split('\t').collect();

    if columns.len() < count {
        return Err(Error::Malformed {
            file,
            line: line_number,
        });
    }

    Ok(columns)
}

impl World {
    fn decode() -> Result<Self> {
        let mut world = Self::default();

        world.load_names_and_countries()?;
        world.load_states()?;
        world.load_cities()?;

        Ok(world)
    }

    fn load_names_and_countries(&mut self) -> Result<()> {
        let names_text = inflate("names", NAMES)?;
        let mut name_lines = names_text.lines();
        let header = name_lines.next().unwrap_or_default();
        self.locales = header.split('\t').skip(1).map(str::to_owned).collect();

        let mut names: HashMap<&str, BTreeMap<String, String>> = HashMap::new();

        for (index, line) in name_lines.enumerate() {
            let cols = columns("names", index + 2, line, 1)?;
            let entry = names.entry(cols[0]).or_default();

            for (locale, name) in self.locales.iter().zip(cols.iter().skip(1)) {
                if !name.trim().is_empty() {
                    entry.insert(locale.clone(), name.trim().to_owned());
                }
            }
        }

        let text = inflate("countries", COUNTRIES)?;

        for (index, line) in text.lines().enumerate() {
            let n = index + 1;
            let c = columns("countries", n, line, 17)?;
            let alpha2 = c[0].to_owned();

            self.countries.push(Country {
                flag: flag_emoji(&alpha2),
                names: names.remove(c[0]).unwrap_or_default(),
                alpha3: c[1].to_owned(),
                numeric: number("countries", n, c[2])?,
                name: c[3].to_owned(),
                capital: some(c[4]),
                continent: Continent::from_code(c[5]),
                currency_code: some(c[6]),
                currency_name: some(c[7]),
                phone_code: some(c[8]),
                tld: some(c[9]),
                languages: list(c[10], ','),
                population: number("countries", n, c[12]).unwrap_or(0),
                area: number("countries", n, c[11]).unwrap_or(0.0),
                geoname_id: number("countries", n, c[13]).unwrap_or(0),
                postal_code_format: some(c[14]),
                neighbours: list(c[15], ','),
                timezones: list(c[16], ';'),
                alpha2,
            });
        }

        self.countries.sort_by(|a, b| a.alpha2.cmp(&b.alpha2));

        for (index, country) in self.countries.iter().enumerate() {
            self.by_alpha2.insert(country.alpha2.clone(), index);
            self.by_alpha3.insert(country.alpha3.clone(), index);

            if country.numeric != 0 {
                self.by_numeric.insert(country.numeric, index);
            }
        }

        // English names first, so a name another locale spells the same way cannot take the key.
        for (index, country) in self.countries.iter().enumerate() {
            self.by_name.entry(fold(&country.name)).or_insert(index);

            if let Some(english) = country.names.get("en") {
                self.by_name.entry(fold(english)).or_insert(index);
            }
        }

        for (index, country) in self.countries.iter().enumerate() {
            for name in country.names.values() {
                self.by_name.entry(fold(name)).or_insert(index);
            }
        }

        self.country_keys = self.by_name.iter().map(|(key, index)| (key.clone(), *index)).collect();
        self.country_keys.sort();

        Ok(())
    }

    fn load_states(&mut self) -> Result<()> {
        let text = inflate("states", STATES)?;

        for (index, line) in text.lines().enumerate() {
            let n = index + 1;
            let c = columns("states", n, line, 5)?;

            self.states.push(State {
                country: c[0].to_owned(),
                code: c[1].to_owned(),
                name: c[2].to_owned(),
                ascii_name: c[3].to_owned(),
                geoname_id: number("states", n, c[4])?,
            });
        }

        self.states
            .sort_by(|a, b| (&a.country, &a.code).cmp(&(&b.country, &b.code)));
        self.state_ranges = ranges(&self.states, |state| state.country.clone());

        for (index, state) in self.states.iter().enumerate() {
            for name in [&state.name, &state.ascii_name] {
                let key = fold(name);

                self.state_names
                    .entry((state.country.clone(), key.clone()))
                    .or_insert(index);

                for suffix in STATE_SUFFIXES {
                    if let Some(short) = key.strip_suffix(suffix)
                        && !short.is_empty()
                    {
                        self.state_names
                            .entry((state.country.clone(), short.to_owned()))
                            .or_insert(index);
                    }
                }
            }
        }

        Ok(())
    }

    fn load_cities(&mut self) -> Result<()> {
        let text = inflate("cities", CITIES)?;

        for (index, line) in text.lines().enumerate() {
            let n = index + 1;
            let c = columns("cities", n, line, 10)?;

            self.cities.push(City {
                geoname_id: number("cities", n, c[0])?,
                name: c[1].to_owned(),
                ascii_name: c[2].to_owned(),
                latitude: number("cities", n, c[3])?,
                longitude: number("cities", n, c[4])?,
                population: number("cities", n, c[5]).unwrap_or(0),
                country: c[6].to_owned(),
                state_code: some(c[7]),
                feature_code: c[8].to_owned(),
                timezone: some(c[9]),
            });
        }

        // Stable: the files are already ordered by name inside a state, which this keeps.
        self.cities.sort_by(|a, b| {
            (&a.country, a.state_code.as_deref().unwrap_or(""))
                .cmp(&(&b.country, b.state_code.as_deref().unwrap_or("")))
        });
        self.city_country_ranges = ranges(&self.cities, |city| city.country.clone());
        self.city_state_ranges = ranges(&self.cities, |city| {
            (city.country.clone(), city.state_code.clone().unwrap_or_default())
        });

        for (index, city) in self.cities.iter().enumerate() {
            self.city_by_id.insert(city.geoname_id, index);

            let name_key = fold(&city.name);
            let ascii_key = fold(&city.ascii_name);

            if ascii_key != name_key && !ascii_key.is_empty() {
                self.city_keys.push((ascii_key, city.geoname_id));
            }

            self.city_keys.push((name_key, city.geoname_id));
        }

        self.city_keys.sort();

        Ok(())
    }

    /// Why the embedded data could not be decoded, `None` normally.
    #[must_use]
    pub fn load_error(&self) -> Option<&Error> {
        self.error.as_ref()
    }

    /// The locale codes that have localized country names.
    #[must_use]
    pub fn locales(&self) -> &[String] {
        &self.locales
    }

    /// Every country, ordered by alpha-2 code.
    #[must_use]
    pub fn countries(&self) -> &[Country] {
        &self.countries
    }

    /// A country by ISO code: alpha-2 (`"tr"`), alpha-3 (`"TUR"`) or numeric (`"792"`), case insensitive.
    #[must_use]
    pub fn country(&self, code: &str) -> Option<&Country> {
        let code = code.trim();

        let index = match code.len() {
            2 => self.by_alpha2.get(&code.to_ascii_uppercase()),
            3 if code.bytes().all(|byte| byte.is_ascii_digit()) => {
                code.parse().ok().and_then(|numeric| self.by_numeric.get(&numeric))
            }
            3 => self.by_alpha3.get(&code.to_ascii_uppercase()),
            _ => None,
        }?;

        self.countries.get(*index)
    }

    /// A country by name in any of the locales, case and accent insensitive (`"turkiye"`, `"Almanya"`, `"Germany"`).
    #[must_use]
    pub fn country_by_name(&self, name: &str) -> Option<&Country> {
        self.by_name
            .get(&fold(name))
            .and_then(|index| self.countries.get(*index))
    }

    /// A country by code, then by name.
    #[must_use]
    pub fn find_country(&self, query: &str) -> Option<&Country> {
        self.country(query).or_else(|| self.country_by_name(query))
    }

    /// The countries one of whose names starts with `query` (every locale), then those that contain it as a word
    /// prefix, at most `limit`. Ordered by name.
    #[must_use]
    pub fn search_countries(&self, query: &str, limit: usize) -> Vec<&Country> {
        let key = fold(query);

        if key.is_empty() {
            return Vec::new();
        }

        let mut found: Vec<usize> = Vec::new();
        let start = self
            .country_keys
            .partition_point(|(name, _)| name.as_str() < key.as_str());

        for (name, index) in &self.country_keys[start..] {
            if !name.starts_with(&key) {
                break;
            }

            if !found.contains(index) {
                found.push(*index);
            }
        }

        let word = format!(" {key}");

        for (name, index) in &self.country_keys {
            if name.contains(&word) && !found.contains(index) {
                found.push(*index);
            }
        }

        let mut countries: Vec<&Country> = found
            .into_iter()
            .filter_map(|index| self.countries.get(index))
            .collect();

        countries.sort_by(|a, b| a.name.cmp(&b.name));
        countries.truncate(limit);
        countries
    }

    /// The states of a country, ordered by code. Empty for an unknown country or one without states.
    #[must_use]
    pub fn states(&self, country: &str) -> &[State] {
        self.state_ranges
            .get(&country.trim().to_ascii_uppercase())
            .and_then(|(start, end)| self.states.get(*start..*end))
            .unwrap_or_default()
    }

    /// A state by its GeoNames admin1 code.
    #[must_use]
    pub fn state(&self, country: &str, code: &str) -> Option<&State> {
        let code = code.trim();

        self.states(country)
            .iter()
            .find(|state| state.code.eq_ignore_ascii_case(code))
    }

    /// A state by name, case and accent insensitive, with or without GeoNames' `"Province"`-style suffix.
    #[must_use]
    pub fn state_by_name(&self, country: &str, name: &str) -> Option<&State> {
        let key = (country.trim().to_ascii_uppercase(), fold(name));

        self.state_names.get(&key).and_then(|index| self.states.get(*index))
    }

    /// Every state of every country.
    #[must_use]
    pub fn all_states(&self) -> &[State] {
        &self.states
    }

    /// Every city, grouped by country and state.
    #[must_use]
    pub fn all_cities(&self) -> &[City] {
        &self.cities
    }

    /// The cities of a country, grouped by state, ordered by name inside a state.
    #[must_use]
    pub fn cities_in_country(&self, country: &str) -> &[City] {
        self.city_country_ranges
            .get(&country.trim().to_ascii_uppercase())
            .and_then(|(start, end)| self.cities.get(*start..*end))
            .unwrap_or_default()
    }

    /// The cities of a state (GeoNames admin1 code), ordered by name.
    #[must_use]
    pub fn cities_in_state(&self, country: &str, state: &str) -> &[City] {
        self.city_state_ranges
            .get(&(country.trim().to_ascii_uppercase(), state.trim().to_owned()))
            .and_then(|(start, end)| self.cities.get(*start..*end))
            .unwrap_or_default()
    }

    /// A city by GeoNames id.
    #[must_use]
    pub fn city(&self, geoname_id: u32) -> Option<&City> {
        self.city_by_id
            .get(&geoname_id)
            .and_then(|index| self.cities.get(*index))
    }

    /// The cities whose name (or ASCII name) starts with `prefix`, case and accent insensitive, the most populated
    /// first, at most `limit`.
    #[must_use]
    pub fn search_cities(&self, prefix: &str, limit: usize) -> Vec<&City> {
        let key = fold(prefix);

        if key.is_empty() {
            return Vec::new();
        }

        let start = self.city_keys.partition_point(|(name, _)| name.as_str() < key.as_str());
        let mut found: Vec<&City> = Vec::new();

        for (name, id) in &self.city_keys[start..] {
            if !name.starts_with(&key) {
                break;
            }

            if let Some(city) = self.city(*id)
                && !found.iter().any(|known| known.geoname_id == city.geoname_id)
            {
                found.push(city);
            }
        }

        sort_by_population(&mut found);
        found.truncate(limit);
        found
    }

    /// Like [`World::search_cities`], inside one country (and one state when `state` is given).
    #[must_use]
    pub fn search_cities_in(&self, country: &str, state: Option<&str>, prefix: &str, limit: usize) -> Vec<&City> {
        let key = fold(prefix);
        let pool = match state {
            Some(state) => self.cities_in_state(country, state),
            None => self.cities_in_country(country),
        };
        let mut found: Vec<&City> = pool
            .iter()
            .filter(|city| {
                key.is_empty() || fold(&city.name).starts_with(&key) || fold(&city.ascii_name).starts_with(&key)
            })
            .collect();

        sort_by_population(&mut found);
        found.truncate(limit);
        found
    }

    /// Cities with exactly this name (case and accent insensitive), the most populated first.
    #[must_use]
    pub fn cities_named(&self, name: &str) -> Vec<&City> {
        let key = fold(name);

        if key.is_empty() {
            return Vec::new();
        }

        let start = self
            .city_keys
            .partition_point(|(candidate, _)| candidate.as_str() < key.as_str());
        let mut found: Vec<&City> = Vec::new();

        for (candidate, id) in &self.city_keys[start..] {
            if *candidate != key {
                break;
            }

            if let Some(city) = self.city(*id)
                && !found.iter().any(|known| known.geoname_id == city.geoname_id)
            {
                found.push(city);
            }
        }

        sort_by_population(&mut found);
        found
    }

    /// The `limit` cities nearest to a point, closest first, with the distance in kilometres. A simple haversine scan
    /// over every city. Coordinates outside the valid range give an empty result.
    #[must_use]
    pub fn nearest_cities(&self, latitude: f64, longitude: f64, limit: usize) -> Vec<(&City, f64)> {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) || limit == 0 {
            return Vec::new();
        }

        let mut distances: Vec<(f64, usize)> = self
            .cities
            .iter()
            .enumerate()
            .map(|(index, city)| (city.distance_to(latitude, longitude), index))
            .collect();
        let limit = limit.min(distances.len());

        if limit == 0 {
            return Vec::new();
        }

        distances.select_nth_unstable_by(limit - 1, |a, b| a.0.total_cmp(&b.0));
        distances.truncate(limit);
        distances.sort_by(|a, b| a.0.total_cmp(&b.0));

        distances
            .into_iter()
            .filter_map(|(distance, index)| self.cities.get(index).map(|city| (city, distance)))
            .collect()
    }

    /// The city nearest to a point and its distance in kilometres.
    #[must_use]
    pub fn nearest_city(&self, latitude: f64, longitude: f64) -> Option<(&City, f64)> {
        self.nearest_cities(latitude, longitude, 1).into_iter().next()
    }
}

fn sort_by_population(cities: &mut [&City]) {
    cities.sort_by(|a, b| {
        b.population
            .cmp(&a.population)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.geoname_id.cmp(&b.geoname_id))
    });
}

/// The index range of each key in a slice whose equal keys are adjacent.
fn ranges<T, K: std::hash::Hash + Eq>(items: &[T], key: impl Fn(&T) -> K) -> HashMap<K, (usize, usize)> {
    let mut ranges: HashMap<K, (usize, usize)> = HashMap::new();

    for (index, item) in items.iter().enumerate() {
        ranges
            .entry(key(item))
            .and_modify(|range| range.1 = index + 1)
            .or_insert((index, index + 1));
    }

    ranges
}
