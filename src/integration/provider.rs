use ::laravel::config::{Config, Env};
use ::laravel::container::{Container, Registrar};
use ::laravel::foundation::ServiceProvider;

use crate::integration::config::WorldConfig;
use crate::integration::service::WorldService;

/// Registers the `world` config section, the [`WorldService`] singleton and, with the `database` feature, the
/// package's migrations and the `world:seed` and `world:install` commands.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_world::WorldServiceProvider);
/// })
/// ```
///
/// Then run `laravel migrate` to create the `countries`, `states` and `cities` tables, and `laravel world:seed` to fill
/// them. The JSON routes are yours to place: call [`routes`](crate::routes) in your routing.
///
/// Booting fails when `WORLD_LOCALE` is not a locale with country names, or when `WORLD_CITIES_SOURCE=database` is set
/// in a build without the `database` feature.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorldServiceProvider;

::laravel::db::migrations!(fn migrations = "database/migrations");

impl ServiceProvider for WorldServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        #[cfg(feature = "database")]
        app.migrations().add(migrations());

        app.singleton(async |app| Ok(WorldService::new(app.config().section::<WorldConfig>().clone())));

        app.discover(env!("CARGO_CRATE_NAME"));
    }

    async fn boot(&self, app: &Container) -> ::laravel::Result<()> {
        let config = app.config().section::<WorldConfig>();
        let locale = crate::language_of(&config.locale);

        if !crate::LOCALES.contains(&locale.as_str()) {
            return Err(::laravel::Error::msg(format!(
                "WORLD_LOCALE [{}] has no country names. Use one of: {}.",
                config.locale,
                crate::LOCALES.join(", ")
            )));
        }

        #[cfg(not(feature = "database"))]
        if config.cities_source == crate::CitiesSource::Database {
            return Err(::laravel::Error::msg(
                "WORLD_CITIES_SOURCE=database needs the `database` feature of laravel-world",
            ));
        }

        Ok(())
    }
}
