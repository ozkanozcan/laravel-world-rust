//! The service provider: config section, singleton, boot checks and commands.
#![cfg(feature = "laravel")]

mod common;

#[allow(unused_imports)]
use laravel::testing::prelude::*;
use laravel_world::{CitiesSource, WorldConfig, WorldService};

#[tokio::test]
async fn the_config_section_has_the_defaults() {
    let app = common::configure().create();
    let config = app.config().section::<WorldConfig>();

    assert_eq!(config.locale, "en");
    assert_eq!(config.cities_source, CitiesSource::Embedded);
    assert_eq!(config.geonames_url, "https://download.geonames.org/export/dump");
    assert_eq!(config.install_max_mb, 64);
}

#[tokio::test]
async fn the_config_section_reads_the_environment() {
    let app = common::configure()
        .with_envs([
            ("WORLD_LOCALE", "tr"),
            ("WORLD_CITIES_SOURCE", "database"),
            ("WORLD_GEONAMES_URL", "http://mirror.test/dump"),
            ("WORLD_INSTALL_MAX_MB", "8"),
        ])
        .create();
    let config = app.config().section::<WorldConfig>();

    assert_eq!(config.locale, "tr");
    assert_eq!(config.cities_source, CitiesSource::Database);
    assert_eq!(config.geonames_url, "http://mirror.test/dump");
    assert_eq!(config.install_max_mb, 8);
}

#[tokio::test]
async fn the_service_is_a_singleton_using_the_config_locale() {
    let app = common::configure().with_env("WORLD_LOCALE", "tr_TR").create();
    let first = app.resolve::<WorldService>().await;
    let second = app.resolve::<WorldService>().await;

    assert!(std::ptr::eq(&*first, &*second));
    assert_eq!(first.locale(), "tr");
    assert_eq!(first.config().locale, "tr_TR");

    let germany = laravel_world::country("DE").expect("DE exists");
    assert_eq!(first.country_name(germany), "Almanya");
}

#[test]
fn cities_sources_parse() {
    assert_eq!("embedded".parse(), Ok(CitiesSource::Embedded));
    assert_eq!(" Database ".parse(), Ok(CitiesSource::Database));
    assert_eq!("db".parse(), Ok(CitiesSource::Database));
    assert!("csv".parse::<CitiesSource>().is_err());
    assert_eq!(CitiesSource::Database.to_string(), "database");
}

#[tokio::test]
async fn booting_succeeds_with_the_defaults() {
    common::configure()
        .create()
        .boot()
        .await
        .expect("the application should boot");
}

#[tokio::test]
async fn booting_fails_with_an_unknown_locale() {
    let error = common::configure()
        .with_env("WORLD_LOCALE", "xx")
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("WORLD_LOCALE [xx]"), "{error}");
}

#[cfg(not(feature = "database"))]
#[tokio::test]
async fn booting_fails_with_the_database_source_in_a_build_without_the_database_feature() {
    let error = common::configure()
        .with_env("WORLD_CITIES_SOURCE", "database")
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("`database` feature"), "{error}");
}

#[cfg(feature = "database")]
#[tokio::test]
async fn the_commands_are_registered() {
    let app = common::app().await;

    for command in ["world:seed", "world:install"] {
        app.command(&format!("{command} --help")).await.assert_successful();
    }
}

#[tokio::test]
async fn the_service_lists_countries_states_and_cities() {
    use laravel_world::ListQuery;

    let app = common::app().await;
    let service = app.resolve::<WorldService>().await;

    let countries = service.countries(Some("tr"), Some("alm"));

    assert!(
        countries
            .iter()
            .any(|country| country.code == "DE" && country.name == "Almanya")
    );
    assert_eq!(service.states("TR").map(|states| states.len()), Some(81));
    assert_eq!(service.states("XX"), None);

    let cities = service
        .cities("TR", Some("34"), &ListQuery::default())
        .await
        .expect("the embedded source cannot fail")
        .expect("the state exists");

    assert!(cities.len() > 20);
    assert!(
        service
            .cities("XX", None, &ListQuery::default())
            .await
            .expect("no failure")
            .is_none()
    );
}
