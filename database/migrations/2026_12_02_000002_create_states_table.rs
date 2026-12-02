use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("states", |table| {
            table.id();
            // The alpha-2 code of the country (countries.alpha2).
            table.string("country_code").length(2);
            // The GeoNames admin1 code, unique inside the country. Not ISO 3166-2.
            table.string("code").length(20);
            table.string("name");
            table.string("ascii_name");
            table.big_integer("geoname_id").default(0);

            table.unique(["country_code", "code"]);
        })
        .await
}
