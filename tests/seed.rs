//! The migrations, the models and `world:seed` against the framework's in-memory SQLite.
#![cfg(feature = "database")]

mod common;

use laravel::db;
use laravel::testing::prelude::*;
use laravel_world::{WorldCity, WorldCountry, WorldState, seed, world};

#[tokio::test]
async fn migrations_create_the_three_tables() {
    let app = common::app().await;

    app.assert_database_count("countries", 0).await;
    app.assert_database_count("states", 0).await;
    app.assert_database_count("cities", 0).await;
}

#[tokio::test]
async fn seeding_without_cities_writes_countries_and_states() {
    let app = common::app().await;

    app.command("world:seed --skip-cities")
        .await
        .assert_successful()
        .assert_error_output_contains("Seeded 250 countries, 3865 states and 0 cities.");
    app.assert_database_count("countries", 250).await;
    app.assert_database_count("states", 3865).await;
    app.assert_database_count("cities", 0).await;
}

#[tokio::test]
async fn seeding_writes_every_embedded_row() {
    let app = common::app().await;
    let cities = world().all_cities().len();

    app.command("world:seed")
        .await
        .assert_successful()
        .assert_error_output_contains(&format!("Seeded 250 countries, 3865 states and {cities} cities."));
    app.assert_database_count("cities", cities as u64).await;
    app.assert_database_count("states", 3865).await;
}

#[tokio::test]
async fn seeding_twice_updates_in_place() {
    let app = common::app().await;

    app.command("world:seed --skip-cities").await.assert_successful();

    let id = app
        .scope(async || {
            Ok::<_, laravel::Error>(
                WorldCountry::query()
                    .filter(WorldCountry::alpha2.eq("TR"))
                    .first()
                    .await?
                    .expect("TR is seeded")
                    .id,
            )
        })
        .await
        .expect("query runs");

    // Damage a row and add one of our own; the second run repairs the first and leaves the second alone.
    app.scope(async || {
        db::table("countries")
            .filter(db::col("alpha2").eq("TR"))
            .update(db::values! { name: "Wrong" })
            .await?;
        db::table("countries")
            .insert(db::values! { alpha2: "ZZ", alpha3: "ZZZ", numeric: 999_i64, name: "Mine", names: "{}", languages: "[]", timezones: "[]", flag: "x" })
            .await?;

        Ok::<_, laravel::Error>(())
    })
    .await
    .expect("rows are changed");

    app.command("world:seed --skip-cities").await.assert_successful();
    app.assert_database_count("countries", 251).await;
    app.assert_database_count("states", 3865).await;

    app.scope(async || {
        let turkey = WorldCountry::query()
            .filter(WorldCountry::alpha2.eq("TR"))
            .first()
            .await?
            .expect("TR exists");

        assert_eq!(turkey.id, id);
        assert_eq!(turkey.name, "Turkey");
        assert!(
            WorldCountry::query()
                .filter(WorldCountry::alpha2.eq("ZZ"))
                .first()
                .await?
                .is_some()
        );

        Ok::<_, laravel::Error>(())
    })
    .await
    .expect("assertions hold");
}

#[tokio::test]
async fn the_models_read_back_what_was_seeded() {
    let app = common::app().await;

    app.command("world:seed").await.assert_successful();
    app.scope(async || {
        let turkey = WorldCountry::query()
            .filter(WorldCountry::alpha2.eq("TR"))
            .first()
            .await?
            .expect("TR is seeded");

        assert_eq!(turkey.alpha3, "TUR");
        assert_eq!(turkey.numeric, 792);
        assert_eq!(turkey.name, "Turkey");
        assert_eq!(turkey.capital.as_deref(), Some("Ankara"));
        assert_eq!(turkey.continent.as_deref(), Some("AS"));
        assert_eq!(turkey.currency_code.as_deref(), Some("TRY"));
        assert_eq!(turkey.phone_code.as_deref(), Some("90"));
        assert_eq!(turkey.flag, "\u{1F1F9}\u{1F1F7}");
        assert!(turkey.population > 80_000_000);

        let names: serde_json::Value = serde_json::from_str(&turkey.names).expect("names are JSON");
        let timezones: Vec<String> = serde_json::from_str(&turkey.timezones).expect("timezones are JSON");

        assert_eq!(names["tr"], "Türkiye");
        assert_eq!(names["de"], "Türkei");
        assert_eq!(timezones.first().map(String::as_str), Some("Europe/Istanbul"));

        let provinces = WorldState::query()
            .filter(WorldState::country_code.eq("TR"))
            .count()
            .await?;

        assert_eq!(provinces, 81);

        let istanbul = WorldCity::query()
            .filter(WorldCity::geoname_id.eq(745_044_i64))
            .first()
            .await?
            .expect("Istanbul is seeded");

        assert_eq!(istanbul.name, "Istanbul");
        assert_eq!(istanbul.country_code, "TR");
        assert_eq!(istanbul.state_code.as_deref(), Some("34"));
        assert_eq!(istanbul.feature_code, "PPLA");
        assert_eq!(istanbul.timezone.as_deref(), Some("Europe/Istanbul"));
        assert!(istanbul.population > 10_000_000);
        assert!((istanbul.latitude - 41.01).abs() < 0.1);

        let in_state = WorldCity::query()
            .filter(WorldCity::country_code.eq("TR") & WorldCity::state_code.eq("34"))
            .count()
            .await?;

        assert_eq!(in_state as usize, laravel_world::cities_in_state("TR", "34").len());

        Ok::<_, laravel::Error>(())
    })
    .await
    .expect("assertions hold");
}

#[tokio::test]
async fn the_library_function_seeds_inside_a_scope() {
    let app = common::app().await;

    let report = app.scope(async || seed(false).await).await.expect("seeding succeeds");

    assert_eq!(report.countries, 250);
    assert_eq!(report.states, 3865);
    assert_eq!(report.cities, 0);
}

#[tokio::test]
async fn seeding_before_migrating_fails_with_a_hint() {
    let app = common::configure().create();

    app.command("world:seed --skip-cities")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Did you run the migrations?");
}
