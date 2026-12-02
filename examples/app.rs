//! Seed the world tables of a tiny application with an in-memory SQLite database, then read them back.
//!
//! ```shell
//! cargo run --example app
//! ```
//!
//! In a real application you register `WorldServiceProvider` in `src/app.rs`, run `laravel migrate` and
//! `laravel world:seed`, and call `laravel_world::routes(route)` in your routing for the JSON dropdown routes. To get
//! more cities than the 34 thousand that ship with the crate, run `laravel world:install --cities=1000`.

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;
use laravel_world::{WorldCity, WorldCountry, WorldService, WorldServiceProvider};

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(WorldServiceProvider);
        })
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create();

    // `laravel migrate` and `laravel world:seed` in a real application.
    app.command("migrate --force").await.assert_successful();
    app.command("world:seed").await.assert_successful();

    // What the JSON routes return: countries by name in a locale, then the states of one.
    let service = app.resolve::<WorldService>().await;

    for country in service.countries(Some("tr"), Some("alm")) {
        println!("{} {} ({})", country.flag, country.name, country.code);
    }

    app.scope(async || {
        let turkey = WorldCountry::query()
            .filter(WorldCountry::alpha2.eq("TR"))
            .first()
            .await?;
        let cities = WorldCity::query()
            .filter(WorldCity::country_code.eq("TR"))
            .count()
            .await?;

        println!(
            "{} has {cities} cities in the database; the service says {:?}",
            turkey.map_or_else(String::new, |country| country.name),
            service.states("TR").map(|states| states.len()),
        );

        Ok(())
    })
    .await
}
