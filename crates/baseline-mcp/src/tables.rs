//! The 13 tables of the eval, registered as eval/SPEC.md「註冊方式」says.

use std::path::Path;

use datafusion::error::Result;
use datafusion::prelude::{CsvReadOptions, JsonReadOptions, ParquetReadOptions, SessionContext};

/// Same as `HITS_VIEW_DDL` in DataFusion's clickbench benchmark.
const HITS_VIEW_DDL: &str = r#"
CREATE VIEW hits AS
SELECT * EXCEPT ("EventDate"),
       CAST(CAST("EventDate" AS INTEGER) AS DATE) AS "EventDate"
FROM hits_raw"#;

pub async fn register_all(ctx: &SessionContext, data_dir: &Path) -> Result<()> {
    let at = |path: &str| data_dir.join(path).to_string_lossy().into_owned();

    for (table, path) in [
        ("lineitem", "tpch_sf10/lineitem/"),
        ("orders", "tpch_sf10/orders/"),
        ("customer", "tpch_sf10/customer.parquet"),
        ("part", "tpch_sf10/part.parquet"),
        ("partsupp", "tpch_sf10/partsupp.parquet"),
        ("supplier", "tpch_sf10/supplier.parquet"),
        ("nation", "tpch_sf10/nation.parquet"),
        ("region", "tpch_sf10/region.parquet"),
        ("inventory", "messy/warehouse/Inventory.parquet"),
    ] {
        ctx.register_parquet(table, at(path), ParquetReadOptions::default())
            .await?;
    }

    // These files store their string columns as binary.
    ctx.sql(&format!(
        "CREATE EXTERNAL TABLE hits_raw STORED AS PARQUET LOCATION '{}' \
         OPTIONS ('format.binary_as_string' 'true')",
        at("hits/").replace('\'', "''")
    ))
    .await?
    .collect()
    .await?;
    ctx.sql(HITS_VIEW_DDL).await?.collect().await?;
    // The view keeps its own reference to the provider. Dropping the name
    // leaves exactly the 13 tables of the spec visible to the agent.
    ctx.deregister_table("hits_raw")?;

    ctx.register_csv(
        "customers_export",
        at("messy/crm/customers_export.csv"),
        CsvReadOptions::default(),
    )
    .await?;
    // Schema drift between the monthly files is left as is, on purpose.
    ctx.register_csv(
        "orders_monthly",
        at("messy/orders_monthly/"),
        CsvReadOptions::default(),
    )
    .await?;
    ctx.register_json(
        "tickets",
        at("messy/support/tickets.jsonl"),
        JsonReadOptions::default().file_extension(".jsonl"),
    )
    .await?;
    Ok(())
}
