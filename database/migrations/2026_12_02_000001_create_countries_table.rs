use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("countries", |table| {
            table.id();
            // ISO 3166-1 alpha-2 and alpha-3 codes.
            table.string("alpha2").length(2).unique();
            table.string("alpha3").length(3);
            // ISO 3166-1 numeric code, 0 for Kosovo.
            table.small_integer("numeric");
            // The English name as GeoNames writes it.
            table.string("name");
            // JSON object of localized names by locale, from the Unicode CLDR.
            table.text("names");
            table.string("capital").nullable();
            // GeoNames continent code (AF, AN, AS, EU, NA, OC, SA).
            table.string("continent").length(2).nullable();
            table.string("currency_code").length(3).nullable();
            table.string("currency_name").nullable();
            // Dialing code without the plus sign.
            table.string("phone_code").length(20).nullable();
            table.string("tld").length(10).nullable();
            // JSON arrays.
            table.text("languages");
            table.text("timezones");
            table.big_integer("population").default(0);
            table.double("area").default(0);
            table.big_integer("geoname_id").default(0);
            table.string("postal_code_format").nullable();
            // Flag emoji.
            table.string("flag").length(16);
        })
        .await
}
