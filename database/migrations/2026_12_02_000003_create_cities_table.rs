use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cities", |table| {
            table.id();
            table.big_integer("geoname_id").unique();
            table.string("name");
            table.string("ascii_name");
            table.double("latitude");
            table.double("longitude");
            table.big_integer("population").default(0);
            // The alpha-2 code of the country (countries.alpha2).
            table.string("country_code").length(2);
            // The GeoNames admin1 code of the state (states.code), when the city has one.
            table.string("state_code").length(20).nullable();
            table.string("feature_code").length(10);
            table.string("timezone").nullable();

            table.index(["country_code", "state_code"]);
            table.index("name");
        })
        .await
}
