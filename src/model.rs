use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

/// The continent codes GeoNames uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum Continent {
    /// `AF`
    Africa,
    /// `AN`
    Antarctica,
    /// `AS`
    Asia,
    /// `EU`
    Europe,
    /// `NA`
    NorthAmerica,
    /// `OC`
    Oceania,
    /// `SA`
    SouthAmerica,
}

impl Continent {
    /// Parse a GeoNames continent code (`"EU"`), case insensitive.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_uppercase().as_str() {
            "AF" => Some(Self::Africa),
            "AN" => Some(Self::Antarctica),
            "AS" => Some(Self::Asia),
            "EU" => Some(Self::Europe),
            "NA" => Some(Self::NorthAmerica),
            "OC" => Some(Self::Oceania),
            "SA" => Some(Self::SouthAmerica),
            _ => None,
        }
    }

    /// The two-letter code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Africa => "AF",
            Self::Antarctica => "AN",
            Self::Asia => "AS",
            Self::Europe => "EU",
            Self::NorthAmerica => "NA",
            Self::Oceania => "OC",
            Self::SouthAmerica => "SA",
        }
    }

    /// The English name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Africa => "Africa",
            Self::Antarctica => "Antarctica",
            Self::Asia => "Asia",
            Self::Europe => "Europe",
            Self::NorthAmerica => "North America",
            Self::Oceania => "Oceania",
            Self::SouthAmerica => "South America",
        }
    }
}

impl fmt::Display for Continent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A country or territory (GeoNames `countryInfo`, localized names from the Unicode CLDR).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Country {
    /// ISO 3166-1 alpha-2 code, upper case (`"TR"`).
    pub alpha2: String,
    /// ISO 3166-1 alpha-3 code (`"TUR"`).
    pub alpha3: String,
    /// ISO 3166-1 numeric code (`792`). `0` for Kosovo (`XK`), which has none.
    pub numeric: u16,
    /// The English name as GeoNames writes it (`"Turkey"`). The CLDR English name is `name_in("en")` (`"Türkiye"`).
    pub name: String,
    /// Localized names by CLDR locale code (`"tr"` is `"Türkiye"`). See [`crate::LOCALES`].
    pub names: BTreeMap<String, String>,
    /// The capital, when there is one.
    pub capital: Option<String>,
    /// The continent.
    pub continent: Option<Continent>,
    /// ISO 4217 currency code (`"TRY"`).
    pub currency_code: Option<String>,
    /// The currency name (`"Lira"`).
    pub currency_name: Option<String>,
    /// The international dialing code without `+` (`"90"`; some territories have `"1-242"`).
    pub phone_code: Option<String>,
    /// The top-level domain with its dot (`".tr"`).
    pub tld: Option<String>,
    /// Language tags, the main one first (`["tr-TR", "ku"]`).
    pub languages: Vec<String>,
    /// IANA time zones found in the country's cities, the most populated first.
    pub timezones: Vec<String>,
    /// Population.
    pub population: u64,
    /// Area in square kilometres.
    pub area: f64,
    /// The GeoNames id.
    pub geoname_id: u32,
    /// The postal code pattern (`"#####"`), when the country has postal codes.
    pub postal_code_format: Option<String>,
    /// The alpha-2 codes of the neighbouring countries.
    pub neighbours: Vec<String>,
    /// The flag emoji, computed from the alpha-2 code (`"🇹🇷"`).
    pub flag: String,
}

impl Country {
    /// The name in `locale` (`"tr"`, `"pt_BR"` and `"zh-Hans"` are read as `"tr"`, `"pt"` and `"zh"`). Falls back to
    /// the CLDR English name, then to [`Country::name`].
    #[must_use]
    pub fn name_in(&self, locale: &str) -> &str {
        let language = crate::language_of(locale);

        self.names
            .get(&language)
            .filter(|name| !name.is_empty())
            .or_else(|| self.names.get("en").filter(|name| !name.is_empty()))
            .map_or(self.name.as_str(), String::as_str)
    }

    /// The main language tag, when there is one.
    #[must_use]
    pub fn main_language(&self) -> Option<&str> {
        self.languages.first().map(String::as_str)
    }

    /// The states and provinces of this country (GeoNames admin1).
    #[must_use]
    pub fn states(&self) -> &'static [State] {
        crate::states(&self.alpha2)
    }

    /// The cities of this country in the embedded data (every city of 15000 people or more, and every capital).
    #[must_use]
    pub fn cities(&self) -> &'static [City] {
        crate::cities_in_country(&self.alpha2)
    }
}

/// The flag emoji of an alpha-2 code: two regional indicator symbols. Anything but two ASCII letters gives an empty
/// string.
///
/// ```
/// assert_eq!(laravel_world::flag_emoji("tr"), "\u{1F1F9}\u{1F1F7}");
/// assert_eq!(laravel_world::flag_emoji("T1"), "");
/// ```
#[must_use]
pub fn flag_emoji(alpha2: &str) -> String {
    let letters: Vec<char> = alpha2.chars().collect();

    if letters.len() != 2 || !letters.iter().all(char::is_ascii_alphabetic) {
        return String::new();
    }

    letters
        .iter()
        .filter_map(|letter| char::from_u32(0x1F1E6 + u32::from(letter.to_ascii_uppercase()) - u32::from('A')))
        .collect()
}

/// A first-level subdivision: state, province, region (GeoNames admin1).
///
/// The code is GeoNames' own, not ISO 3166-2: `"34"` for Istanbul in `"TR"`, `"CA"` for California in `"US"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct State {
    /// The alpha-2 code of the country.
    pub country: String,
    /// The GeoNames admin1 code, unique inside the country (`"34"`).
    pub code: String,
    /// The name.
    pub name: String,
    /// The name in ASCII letters only.
    pub ascii_name: String,
    /// The GeoNames id.
    pub geoname_id: u32,
}

impl State {
    /// The GeoNames key, `country.code` (`"TR.34"`).
    #[must_use]
    pub fn full_code(&self) -> String {
        format!("{}.{}", self.country, self.code)
    }

    /// The cities of this state in the embedded data.
    #[must_use]
    pub fn cities(&self) -> &'static [City] {
        crate::cities_in_state(&self.country, &self.code)
    }
}

/// A populated place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct City {
    /// The GeoNames id.
    pub geoname_id: u32,
    /// The name.
    pub name: String,
    /// The name in ASCII letters only.
    pub ascii_name: String,
    /// Latitude in degrees (WGS84).
    pub latitude: f64,
    /// Longitude in degrees (WGS84).
    pub longitude: f64,
    /// Population, `0` when unknown.
    pub population: u64,
    /// The alpha-2 code of the country.
    pub country: String,
    /// The GeoNames admin1 code of the state, when the city has one.
    pub state_code: Option<String>,
    /// The GeoNames feature code (`"PPLC"` capital, `"PPLA"` seat of a first-level division, `"PPL"` other).
    pub feature_code: String,
    /// The IANA time zone (`"Europe/Istanbul"`).
    pub timezone: Option<String>,
}

impl City {
    /// Whether this is a national capital (feature code `PPLC`).
    #[must_use]
    pub fn is_capital(&self) -> bool {
        self.feature_code == "PPLC"
    }

    /// The great-circle distance in kilometres to a point.
    #[must_use]
    pub fn distance_to(&self, latitude: f64, longitude: f64) -> f64 {
        crate::haversine_km(self.latitude, self.longitude, latitude, longitude)
    }
}
