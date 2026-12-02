#![allow(dead_code)]

use laravel::Application;
#[cfg(feature = "database")]
use laravel::config::database::ConnectionConfig;
use laravel::foundation::ApplicationBuilder;
#[allow(unused_imports)]
use laravel::testing::prelude::*;
use laravel_world::WorldServiceProvider;

/// A test application with the provider, an in-memory SQLite database and the JSON routes.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(WorldServiceProvider);
        })
        .with_config(|config, _| {
            #[cfg(feature = "database")]
            {
                let mut connection = ConnectionConfig::new("sqlite::memory:");
                connection.max_connections = 1;
                config.database.default = "app".into();
                config.database.add_connection("app", connection);
            }

            #[cfg(not(feature = "database"))]
            let _ = config;
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                laravel_world::routes(route);
                laravel_world::routes_with_prefix(route, "/api/geo");
            });
        })
}

/// The application with the package's migrations run.
pub async fn migrated(app: Application) -> Application {
    #[cfg(feature = "database")]
    app.command("migrate").await.assert_successful();

    app
}

/// The default test application, migrated.
pub async fn app() -> Application {
    migrated(configure().create()).await
}
