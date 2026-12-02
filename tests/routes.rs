//! The JSON routes for dependent dropdowns, through real requests.
#![cfg(feature = "laravel")]

mod common;

#[cfg(feature = "database")]
use laravel::db;
use laravel::testing::prelude::*;
#[cfg(feature = "database")]
use serde_json::Value;

fn names(response: &laravel::testing::TestResponse) -> Vec<String> {
    response
        .json()
        .as_array()
        .expect("an array")
        .iter()
        .map(|item| item["name"].as_str().expect("a name").to_owned())
        .collect()
}

#[tokio::test]
async fn countries_are_listed_in_english_by_default() {
    let app = common::app().await;
    let response = app.get("/world/countries").await;

    response.assert_ok();

    let list = response.json();
    let list = list.as_array().expect("an array");

    assert_eq!(list.len(), 250);

    let turkey = list
        .iter()
        .find(|country| country["code"] == "TR")
        .expect("TR is listed");

    assert_eq!(turkey["alpha3"], "TUR");
    assert_eq!(turkey["name"], "Türkiye");
    assert_eq!(turkey["flag"], "\u{1F1F9}\u{1F1F7}");
    assert_eq!(turkey["phone_code"], "90");
    assert_eq!(turkey["continent"], "AS");

    let names = names(&response);
    let germany = names.iter().position(|name| name == "Germany").expect("Germany");
    let france = names.iter().position(|name| name == "France").expect("France");

    assert!(france < germany, "the list is ordered by name");
}

#[tokio::test]
async fn countries_follow_the_locale_query_and_the_default_locale() {
    let app = common::app().await;

    let response = app.get("/world/countries?locale=tr").await;
    let found = response.json();

    assert!(
        found
            .as_array()
            .expect("an array")
            .iter()
            .any(|country| country["code"] == "DE" && country["name"] == "Almanya")
    );

    let app = common::migrated(common::configure().with_env("WORLD_LOCALE", "de").create()).await;
    let response = app.get("/world/countries").await;

    assert!(names(&response).contains(&"Deutschland".to_owned()));

    // The query string wins over the default.
    let response = app.get("/world/countries?locale=fr").await;

    assert!(names(&response).contains(&"Allemagne".to_owned()));

    // An unknown locale falls back to English.
    let response = app.get("/world/countries?locale=xx").await;

    assert!(names(&response).contains(&"Germany".to_owned()));
}

#[tokio::test]
async fn countries_can_be_searched_by_prefix_in_any_language() {
    let app = common::app().await;
    let response = app.get("/world/countries?q=alma&locale=tr").await;
    let found = response.json();
    let found = found.as_array().expect("an array");

    assert!(found.iter().any(|country| country["code"] == "DE"));
    assert!(found.len() < 10);

    app.get("/world/countries?q=zzzzzz")
        .await
        .assert_ok()
        .assert_json_count(0);
}

#[tokio::test]
async fn states_of_a_country_by_any_code() {
    let app = common::app().await;

    for country in ["TR", "tr", "TUR", "792"] {
        let response = app.get(format!("/world/countries/{country}/states")).await;

        response.assert_ok().assert_json_count(81);
    }

    let response = app.get("/world/countries/TR/states").await;
    let first = &response.json()[0];

    assert!(first["code"].is_string());
    assert!(first["name"].is_string());

    let names = names(&response);

    assert!(names.contains(&"Ankara".to_owned()));
    assert!(names.contains(&"Istanbul".to_owned()));
}

#[tokio::test]
async fn an_unknown_country_is_a_404() {
    let app = common::app().await;

    app.get("/world/countries/XX/states").await.assert_status(404);
    app.get("/world/countries/XX/cities").await.assert_status(404);
    app.get("/world/countries/XX/states/01/cities").await.assert_status(404);
}

#[tokio::test]
async fn cities_of_a_state() {
    let app = common::app().await;
    let response = app.get("/world/countries/TR/states/34/cities").await;

    response.assert_ok();

    let cities = response.json();
    let cities = cities.as_array().expect("an array");

    assert!(cities.len() > 20);
    assert!(cities.iter().all(|city| city["state"] == "34"));
    assert!(cities.iter().any(|city| city["name"] == "Üsküdar"));

    let city = &cities[0];

    assert!(city["id"].is_u64());
    assert!(city["latitude"].is_f64());
    assert!(city["longitude"].is_f64());
    assert!(city["population"].is_u64());
    assert_eq!(city["timezone"], "Europe/Istanbul");

    // An unknown state of a known country is a 404.
    app.get("/world/countries/TR/states/999/cities")
        .await
        .assert_status(404);
}

#[tokio::test]
async fn cities_of_a_country_with_a_prefix_and_a_limit() {
    let app = common::app().await;

    let response = app.get("/world/countries/TR/cities?q=ank").await;
    let names = names(&response);

    assert!(names.contains(&"Ankara".to_owned()), "{names:?}");
    assert!(names.iter().all(|name| name.to_lowercase().starts_with("ank")));

    let response = app.get("/world/countries/TR/cities?limit=7").await;

    response.assert_json_count(7);

    let response = app.get("/world/countries/TR/cities?limit=0").await;

    // The limit is clamped to at least one row.
    response.assert_json_count(1);

    let response = app.get("/world/countries/DE/cities?q=%C3%BCber").await;

    // Accent insensitive: "über" finds "Uberlingen"-style names, or nothing, but never fails.
    response.assert_ok();
}

#[tokio::test]
async fn a_custom_prefix_works_too() {
    let app = common::app().await;

    app.get("/api/geo/countries/TR/states")
        .await
        .assert_ok()
        .assert_json_count(81);
}

#[cfg(feature = "database")]
#[tokio::test]
async fn the_database_source_reads_the_cities_table() {
    let app = common::migrated(common::configure().with_env("WORLD_CITIES_SOURCE", "database").create()).await;

    app.command("world:seed --skip-cities").await.assert_successful();
    app.scope(async || {
        db::table("cities")
            .insert([
                db::values! { geoname_id: 1_i64, name: "Zeta Town", ascii_name: "Zeta Town", latitude: 1.0, longitude: 2.0, population: 10_u64, country_code: "TR", state_code: "34", feature_code: "PPL", timezone: "Europe/Istanbul" },
                db::values! { geoname_id: 2_i64, name: "Alpha Town", ascii_name: "Alpha Town", latitude: 1.5, longitude: 2.5, population: 20_u64, country_code: "TR", state_code: "34", feature_code: "PPL", timezone: "Europe/Istanbul" },
                db::values! { geoname_id: 3_i64, name: "Beta Town", ascii_name: "Beta Town", latitude: 1.5, longitude: 2.5, population: 20_u64, country_code: "TR", state_code: "06", feature_code: "PPL", timezone: "Europe/Istanbul" },
                db::values! { geoname_id: 4_i64, name: "Elsewhere", ascii_name: "Elsewhere", latitude: 1.5, longitude: 2.5, population: 20_u64, country_code: "DE", state_code: "16", feature_code: "PPL", timezone: "Europe/Berlin" },
            ])
            .await?;

        Ok::<_, laravel::Error>(())
    })
    .await
    .expect("rows are inserted");

    let response = app.get("/world/countries/TR/cities").await;

    assert_eq!(names(&response), ["Alpha Town", "Beta Town", "Zeta Town"]);

    let response = app.get("/world/countries/TR/states/34/cities").await;

    assert_eq!(names(&response), ["Alpha Town", "Zeta Town"]);

    let response = app.get("/world/countries/TR/cities?q=zet").await;

    assert_eq!(names(&response), ["Zeta Town"]);

    let response = app.get("/world/countries/TR/cities?limit=1").await;

    assert_eq!(names(&response), ["Alpha Town"]);

    // The state must exist in the states table.
    app.get("/world/countries/TR/states/999/cities")
        .await
        .assert_status(404);

    let first: Value = app.get("/world/countries/TR/cities").await.json();

    assert_eq!(first[0]["id"], 2);
    assert_eq!(first[0]["state"], "34");

    // Countries and states still come from the embedded data.
    app.get("/world/countries/TR/states").await.assert_json_count(81);
}
