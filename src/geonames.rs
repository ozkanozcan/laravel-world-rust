//! Reading the GeoNames dump format. [`parse_city_line`] is what `world:install` uses for the runtime downloads.

use crate::error::ParseError;
use crate::model::City;

/// The number of tab separated columns of a GeoNames `cities*.txt` line.
pub const CITY_COLUMNS: usize = 19;

fn refuse(reason: &'static str) -> ParseError {
    ParseError { reason }
}

/// Parse one line of a GeoNames `cities500.txt`, `cities1000.txt` or `cities15000.txt` file.
///
/// The columns are `geonameid, name, asciiname, alternatenames, latitude, longitude, feature class, feature code,
/// country code, cc2, admin1, admin2, admin3, admin4, population, elevation, dem, timezone, modification date`. The
/// alternate names are not kept. A line is refused when it has too few columns, a non-numeric id or coordinate, a
/// coordinate out of range, an empty name or a country code that is not two capital letters.
///
/// ```
/// let line = "745044\tIstanbul\tIstanbul\tConstantinople\t41.01384\t28.94966\tP\tPPLA\tTR\t\t34\t\t\t\t15701602\t\t39\tEurope/Istanbul\t2025-05-04";
/// let city = laravel_world::geonames::parse_city_line(line).unwrap();
///
/// assert_eq!(city.name, "Istanbul");
/// assert_eq!(city.state_code.as_deref(), Some("34"));
/// assert_eq!(city.population, 15_701_602);
/// ```
///
/// # Errors
/// [`ParseError`] names the first problem.
pub fn parse_city_line(line: &str) -> Result<City, ParseError> {
    let columns: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();

    if columns.len() < CITY_COLUMNS {
        return Err(refuse("too few columns"));
    }

    let geoname_id: u32 = columns[0]
        .parse()
        .map_err(|_| refuse("the geonameid is not a number"))?;
    let latitude: f64 = columns[4].parse().map_err(|_| refuse("the latitude is not a number"))?;
    let longitude: f64 = columns[5]
        .parse()
        .map_err(|_| refuse("the longitude is not a number"))?;

    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(refuse("the coordinates are out of range"));
    }

    let name = columns[1].trim();

    if name.is_empty() {
        return Err(refuse("the name is empty"));
    }

    let country = columns[8];

    if country.len() != 2 || !country.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(refuse("the country code is not two capital letters"));
    }

    let ascii_name = columns[2].trim();
    let population = match columns[14].trim() {
        "" => 0,
        value => value.parse().map_err(|_| refuse("the population is not a number"))?,
    };
    let state_code = columns[10].trim();
    let timezone = columns[17].trim();

    Ok(City {
        geoname_id,
        name: name.to_owned(),
        ascii_name: if ascii_name.is_empty() { name } else { ascii_name }.to_owned(),
        latitude,
        longitude,
        population,
        country: country.to_owned(),
        // GeoNames writes `00` for places without a first-level division.
        state_code: (!state_code.is_empty() && state_code != "00").then(|| state_code.to_owned()),
        feature_code: columns[7].trim().to_owned(),
        timezone: (!timezone.is_empty()).then(|| timezone.to_owned()),
    })
}
