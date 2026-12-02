//! The embedded data: integrity, lookups, localized names, search and nearest city. No framework needed.

use laravel_world::{
    Continent, LOCALES, cities_in_country, cities_in_state, cities_named, city, countries, country, country_by_name,
    data_version, find_country, flag_emoji, nearest_cities, nearest_city, search_cities, search_countries, state,
    state_by_name, states, world,
};

#[test]
fn the_embedded_data_decodes() {
    assert!(world().load_error().is_none(), "{:?}", world().load_error());
    assert_eq!(world().locales(), LOCALES);
}

#[test]
fn data_integrity() {
    assert_eq!(countries().len(), 250);
    assert_eq!(world().all_states().len(), 3865);
    assert!(world().all_cities().len() > 30_000);

    let mut seen = std::collections::HashSet::new();
    for country in countries() {
        assert_eq!(country.alpha2.len(), 2, "{country:?}");
        assert_eq!(country.alpha3.len(), 3, "{country:?}");
        assert!(country.numeric > 0 || country.alpha2 == "XK", "{country:?}");
        assert!(!country.name.is_empty());
        assert!(country.continent.is_some(), "{} has no continent", country.alpha2);
        assert_eq!(country.flag.chars().count(), 2);
        assert!(
            country.names.contains_key("en"),
            "{} has no English name",
            country.alpha2
        );
        assert!(seen.insert(&country.alpha2), "duplicate {}", country.alpha2);
    }

    // Every state belongs to a known country, every city to a known country and (when set) a known state.
    for state in world().all_states() {
        assert!(country(&state.country).is_some(), "{state:?}");
    }
    let mut ids = std::collections::HashSet::new();
    let mut orphans = 0_usize;
    for city in world().all_cities() {
        assert!(country(&city.country).is_some(), "{city:?}");
        assert!((-90.0..=90.0).contains(&city.latitude) && (-180.0..=180.0).contains(&city.longitude));
        assert!(ids.insert(city.geoname_id), "duplicate city id {}", city.geoname_id);

        if let Some(code) = &city.state_code
            && state(&city.country, code).is_none()
        {
            orphans += 1;
        }
    }

    // GeoNames has a few cities whose admin1 code is missing from its own admin1 list.
    assert!(
        orphans * 200 < world().all_cities().len(),
        "{orphans} cities have an unknown state"
    );
}

#[test]
fn the_version_file_names_the_sources() {
    let version = data_version();

    assert!(version.contains("geonames_cities15000="));
    assert!(version.contains("cldr_localenames_full="));
    assert!(version.contains("rows_cities="));
}

#[test]
fn turkey_has_81_provinces() {
    assert_eq!(states("TR").len(), 81);
    assert_eq!(states("tr").len(), 81);
    assert_eq!(state("TR", "34").map(|state| state.name.as_str()), Some("Istanbul"));
    assert_eq!(
        state("TR", "34").map(|state| state.full_code()),
        Some("TR.34".to_owned())
    );
}

#[test]
fn known_countries() {
    let turkey = country("TR").expect("TR exists");

    assert_eq!(turkey.alpha3, "TUR");
    assert_eq!(turkey.numeric, 792);
    assert_eq!(turkey.capital.as_deref(), Some("Ankara"));
    assert_eq!(turkey.continent, Some(Continent::Asia));
    assert_eq!(turkey.currency_code.as_deref(), Some("TRY"));
    assert_eq!(turkey.phone_code.as_deref(), Some("90"));
    assert_eq!(turkey.tld.as_deref(), Some(".tr"));
    assert_eq!(turkey.main_language(), Some("tr-TR"));
    assert_eq!(turkey.timezones.first().map(String::as_str), Some("Europe/Istanbul"));
    assert!(turkey.population > 80_000_000);
    assert!(turkey.area > 700_000.0);
    assert_eq!(turkey.flag, "\u{1F1F9}\u{1F1F7}");
    assert!(turkey.neighbours.contains(&"GR".to_owned()));

    let germany = country("de").expect("DE exists");

    assert_eq!(germany.alpha3, "DEU");
    assert_eq!(germany.currency_code.as_deref(), Some("EUR"));
    assert_eq!(germany.phone_code.as_deref(), Some("49"));
    assert_eq!(germany.continent, Some(Continent::Europe));
    assert_eq!(country("US").and_then(|c| c.capital.as_deref()), Some("Washington"));
}

#[test]
fn countries_are_found_by_alpha2_alpha3_and_numeric_code() {
    for query in ["TR", "tr", "TUR", "tur", "792", " Tr "] {
        assert_eq!(country(query).map(|c| c.alpha2.as_str()), Some("TR"), "{query}");
    }

    assert_eq!(country("004").map(|c| c.alpha2.as_str()), Some("AF"));
    assert!(country("XX").is_none());
    assert!(country("").is_none());
    assert!(country("0000").is_none());
}

#[test]
fn localized_names() {
    let turkey = country("TR").expect("TR exists");

    assert_eq!(turkey.name, "Turkey");
    assert_eq!(turkey.name_in("tr"), "Türkiye");
    assert_eq!(turkey.name_in("en"), "Türkiye");
    assert_eq!(turkey.name_in("de"), "Türkei");
    assert_eq!(turkey.name_in("TR"), "Türkiye");
    assert_eq!(turkey.name_in("tr_TR"), "Türkiye");
    assert_eq!(turkey.name_in("tr-TR"), "Türkiye");

    let germany = country("DE").expect("DE exists");

    assert_eq!(germany.name_in("en"), "Germany");
    assert_eq!(germany.name_in("tr"), "Almanya");
    assert_eq!(germany.name_in("de"), "Deutschland");
    assert_eq!(germany.name_in("fr"), "Allemagne");
    assert_eq!(germany.name_in("ja"), "ドイツ");
    assert_eq!(germany.name_in("zh-Hans"), "德国");
    assert_eq!(germany.name_in("pt_BR"), "Alemanha");

    // An unknown locale falls back to English.
    assert_eq!(germany.name_in("xx"), "Germany");
    assert_eq!(germany.name_in(""), "Germany");
}

#[test]
fn every_country_has_a_name_in_every_locale() {
    let mut missing = Vec::new();

    for country in countries() {
        for locale in LOCALES {
            if country.names.get(locale).is_none_or(String::is_empty) {
                missing.push(format!("{}:{locale}", country.alpha2));
            }
        }
    }

    // CLDR has no entry for a few territories in a few languages; English falls in. Allow a handful at most.
    assert!(
        missing.len() < 50,
        "{} names missing, for example {:?}",
        missing.len(),
        &missing[..5.min(missing.len())]
    );
}

#[test]
fn country_lookup_by_name_ignores_case_and_accents() {
    for name in [
        "Türkiye", "turkiye", "TURKIYE", "Turkey", "türkei", "Turquie", "Turquía",
    ] {
        assert_eq!(country_by_name(name).map(|c| c.alpha2.as_str()), Some("TR"), "{name}");
    }

    for name in ["Almanya", "almanya", "Germany", "Deutschland", "ALLEMAGNE"] {
        assert_eq!(country_by_name(name).map(|c| c.alpha2.as_str()), Some("DE"), "{name}");
    }

    assert!(country_by_name("Atlantis").is_none());
    assert!(country_by_name("").is_none());
    assert_eq!(find_country("deu").map(|c| c.alpha2.as_str()), Some("DE"));
    assert_eq!(find_country("almanya").map(|c| c.alpha2.as_str()), Some("DE"));
}

#[test]
fn country_search_matches_prefixes_in_any_locale() {
    let found: Vec<&str> = search_countries("alm", 10).iter().map(|c| c.alpha2.as_str()).collect();

    assert!(found.contains(&"DE"), "{found:?}");
    assert!(search_countries("", 10).is_empty());
    assert!(search_countries("zzzz", 10).is_empty());
    assert_eq!(search_countries("uni", 3).len(), 3);
}

#[test]
fn flag_emoji_is_computed_from_the_code() {
    assert_eq!(flag_emoji("DE"), "\u{1F1E9}\u{1F1EA}");
    assert_eq!(flag_emoji("us"), "\u{1F1FA}\u{1F1F8}");
    assert_eq!(flag_emoji(""), "");
    assert_eq!(flag_emoji("USA"), "");
    assert_eq!(flag_emoji("1A"), "");
}

#[test]
fn states_by_name() {
    assert_eq!(state_by_name("TR", "istanbul").map(|s| s.code.as_str()), Some("34"));
    assert_eq!(state_by_name("TR", "İstanbul").map(|s| s.code.as_str()), Some("34"));
    assert_eq!(state_by_name("TR", "Izmir").map(|s| s.code.as_str()), Some("35"));
    assert_eq!(state_by_name("TR", "Bursa").map(|s| s.code.as_str()), Some("16"));
    assert_eq!(state_by_name("TR", "Çorum").map(|s| s.code.as_str()), Some("19"));
    assert_eq!(state_by_name("US", "california").map(|s| s.code.as_str()), Some("CA"));
    assert!(state_by_name("TR", "California").is_none());
    assert!(states("XX").is_empty());
}

#[test]
fn cities_of_a_state_and_a_country() {
    let istanbul = cities_in_state("TR", "34");

    assert!(istanbul.len() > 20, "{} cities", istanbul.len());
    assert!(
        istanbul
            .iter()
            .all(|city| city.country == "TR" && city.state_code.as_deref() == Some("34"))
    );
    assert!(istanbul.iter().any(|city| city.name == "Üsküdar"));

    let turkey = cities_in_country("TR");

    assert!(turkey.len() > 300);
    assert!(turkey.iter().all(|city| city.country == "TR"));
    assert!(cities_in_country("tr").len() == turkey.len());
    assert!(cities_in_state("TR", "999").is_empty());
    assert!(cities_in_country("XX").is_empty());
    assert!(turkey.iter().any(|city| city.is_capital() && city.name == "Ankara"));
    assert_eq!(
        laravel_world::country("TR").map(|c| c.cities().len()),
        Some(turkey.len())
    );
    assert_eq!(laravel_world::country("TR").map(|c| c.states().len()), Some(81));
}

#[test]
fn city_lookup_by_id_and_name() {
    let istanbul = city(745_044).expect("Istanbul exists");

    assert_eq!(istanbul.name, "Istanbul");
    assert_eq!(istanbul.country, "TR");
    assert_eq!(istanbul.timezone.as_deref(), Some("Europe/Istanbul"));
    assert!(istanbul.population > 10_000_000);

    let named = cities_named("istanbul");
    assert_eq!(named.first().map(|city| city.geoname_id), Some(745_044));

    let named = cities_named("ISTANBUL");
    assert!(!named.is_empty());
    assert!(cities_named("Nowhereville").is_empty());
    assert!(city(1).is_none());
}

#[test]
fn city_search_by_prefix_is_case_and_accent_insensitive() {
    for prefix in ["ist", "IST", "İst", "Istan"] {
        let found = search_cities(prefix, 5);

        assert_eq!(
            found.first().map(|city| city.name.as_str()),
            Some("Istanbul"),
            "{prefix}"
        );
        assert!(found.len() <= 5);
        assert!(found.windows(2).all(|pair| pair[0].population >= pair[1].population));
    }

    assert!(search_cities("zzzzzz", 5).is_empty());
    assert!(search_cities("", 5).is_empty());
    assert!(search_cities("ist", 0).is_empty());

    // The ASCII name matches too: GeoNames writes Gümüşhane as Guemueshane in ASCII.
    assert!(
        search_cities("Gumus", 5)
            .iter()
            .any(|city| city.name.starts_with("Gümüş"))
    );

    let in_germany = world().search_cities_in("DE", None, "ber", 5);
    assert_eq!(in_germany.first().map(|city| city.name.as_str()), Some("Berlin"));

    let in_state = world().search_cities_in("TR", Some("34"), "", 3);
    assert_eq!(in_state.len(), 3);
}

#[test]
fn nearest_city_to_a_point() {
    let (found, km) = nearest_city(41.0082, 28.9784).expect("there are cities");

    assert_eq!(found.country, "TR");
    assert!(km < 5.0, "{km} km to {}", found.name);

    // The centre of Ankara.
    let (found, km) = nearest_city(39.9208, 32.8541).expect("there are cities");

    assert_eq!(found.name, "Ankara");
    assert!(km < 5.0);

    // London and Paris.
    assert_eq!(
        nearest_city(51.5074, -0.1278).map(|(city, _)| city.country.as_str()),
        Some("GB")
    );
    assert_eq!(
        nearest_city(48.8566, 2.3522).map(|(city, _)| city.name.as_str()),
        Some("Paris 04 Hôtel-de-Ville")
    );

    // Both sides of the antimeridian and a pole are fine.
    assert!(nearest_city(-17.7134, -178.0650).is_some());
    assert!(nearest_city(90.0, 0.0).is_some());
    assert!(nearest_city(0.0, 180.0).is_some());
}

#[test]
fn nearest_cities_are_ordered_by_distance() {
    let near = nearest_cities(41.0082, 28.9784, 5);

    assert_eq!(near.len(), 5);
    assert!(near.windows(2).all(|pair| pair[0].1 <= pair[1].1));
    assert_eq!(
        near[0].0.geoname_id,
        nearest_city(41.0082, 28.9784).map(|(c, _)| c.geoname_id).unwrap_or(0)
    );
    assert!(nearest_cities(41.0, 29.0, 0).is_empty());
}

#[test]
fn nearest_city_refuses_invalid_coordinates() {
    assert!(nearest_city(91.0, 0.0).is_none());
    assert!(nearest_city(0.0, 181.0).is_none());
    assert!(nearest_city(f64::NAN, 0.0).is_none());
    assert!(nearest_city(0.0, f64::INFINITY).is_none());
}

#[test]
fn haversine_distances() {
    let istanbul_ankara = laravel_world::haversine_km(41.0082, 28.9784, 39.9334, 32.8597);

    assert!((istanbul_ankara - 349.0).abs() < 5.0, "{istanbul_ankara}");
    assert!(laravel_world::haversine_km(10.0, 10.0, 10.0, 10.0).abs() < 1e-9);
    // Half the Earth's circumference.
    assert!((laravel_world::haversine_km(0.0, 0.0, 0.0, 180.0) - 20_015.0).abs() < 5.0);
}

#[test]
fn countries_serialize_to_json() {
    let json = serde_json::to_value(country("TR").expect("TR exists")).expect("serializable");

    assert_eq!(json["alpha2"], "TR");
    assert_eq!(json["numeric"], 792);
    assert_eq!(json["names"]["tr"], "Türkiye");
    assert_eq!(json["continent"], "Asia");
    assert_eq!(json["flag"], "\u{1F1F9}\u{1F1F7}");
}

#[test]
fn geonames_city_lines_are_parsed_and_validated() {
    use laravel_world::geonames::parse_city_line;

    let good = "745044\tIstanbul\tIstanbul\tConstantinople,Stamboul\t41.01384\t28.94966\tP\tPPLA\tTR\t\t34\t\t\t\t15701602\t\t39\tEurope/Istanbul\t2025-05-04";
    let city = parse_city_line(good).expect("a valid line");

    assert_eq!(city.geoname_id, 745_044);
    assert_eq!(city.name, "Istanbul");
    assert_eq!(city.country, "TR");
    assert_eq!(city.state_code.as_deref(), Some("34"));
    assert_eq!(city.feature_code, "PPLA");
    assert_eq!(city.population, 15_701_602);
    assert_eq!(city.timezone.as_deref(), Some("Europe/Istanbul"));
    assert!(parse_city_line(&format!("{good}\r\n")).is_ok());

    // No population, no state, no time zone, "00" admin1.
    let bare = "1\tName\t\t\t1.5\t-2.5\tT\tISL\tFK\t\t00\t\t\t\t\t\t\t\t2025-01-01";
    let city = parse_city_line(bare).expect("a valid line");

    assert_eq!(city.population, 0);
    assert_eq!(city.state_code, None);
    assert_eq!(city.timezone, None);
    assert_eq!(city.ascii_name, "Name");

    for (line, reason) in [
        ("1\tName", "too few columns"),
        (
            "x\tName\t\t\t1\t1\tP\tPPL\tTR\t\t\t\t\t\t1\t\t\tEurope/Istanbul\t",
            "geonameid",
        ),
        (
            "1\tName\t\t\tx\t1\tP\tPPL\tTR\t\t\t\t\t\t1\t\t\tEurope/Istanbul\t",
            "latitude",
        ),
        (
            "1\tName\t\t\t91\t1\tP\tPPL\tTR\t\t\t\t\t\t1\t\t\tEurope/Istanbul\t",
            "out of range",
        ),
        (
            "1\tName\t\t\t1\t181\tP\tPPL\tTR\t\t\t\t\t\t1\t\t\tEurope/Istanbul\t",
            "out of range",
        ),
        (
            "1\t \t\t\t1\t1\tP\tPPL\tTR\t\t\t\t\t\t1\t\t\tEurope/Istanbul\t",
            "name is empty",
        ),
        (
            "1\tName\t\t\t1\t1\tP\tPPL\ttr\t\t\t\t\t\t1\t\t\tEurope/Istanbul\t",
            "country code",
        ),
        (
            "1\tName\t\t\t1\t1\tP\tPPL\tTR\t\t\t\t\t\tmany\t\t\tEurope/Istanbul\t",
            "population",
        ),
    ] {
        let error = parse_city_line(line).expect_err(line);

        assert!(error.reason().contains(reason), "{line}: {}", error.reason());
        assert!(error.to_string().contains(reason));
    }
}
