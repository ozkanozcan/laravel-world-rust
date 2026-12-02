//! The embedded world data without any framework.
//!
//! ```shell
//! cargo run --example plain --no-default-features
//! ```

use laravel_world::{cities_in_state, country, country_by_name, nearest_city, search_cities, state_by_name, states};

fn main() {
    let Some(turkey) = country("TR") else {
        return;
    };

    println!(
        "{} {} ({}), capital {}, +{}, {}",
        turkey.flag,
        turkey.name_in("tr"),
        turkey.alpha3,
        turkey.capital.as_deref().unwrap_or("-"),
        turkey.phone_code.as_deref().unwrap_or("-"),
        turkey.currency_code.as_deref().unwrap_or("-"),
    );
    println!(
        "Almanya is {:?}",
        country_by_name("almanya").map(|country| &country.name)
    );
    println!("{} provinces; the first three:", states("TR").len());

    for state in states("TR").iter().take(3) {
        println!("  {} {}", state.code, state.name);
    }

    if let Some(istanbul) = state_by_name("TR", "istanbul") {
        println!(
            "Istanbul has {} cities in the data",
            cities_in_state("TR", &istanbul.code).len()
        );
    }

    for city in search_cities("izm", 3) {
        println!("{} ({}), {} people", city.name, city.country, city.population);
    }

    if let Some((city, km)) = nearest_city(41.0, 29.0) {
        println!("Nearest to 41.0, 29.0: {} at {km:.1} km", city.name);
    }
}
