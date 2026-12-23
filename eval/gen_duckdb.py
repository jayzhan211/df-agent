"""Make the database file that the DuckDB MCP server of the eval opens read-only.

The file holds no data, only one view for each of the 13 tables of eval/SPEC.md, on the same
files that the other servers read. The paths in it are absolute.

Usage: python eval/gen_duckdb.py <data_dir> <out.duckdb>
Run it with the duckdb version of the server, or the server may not be able to read the file.
"""
import os, sys
import duckdb

data, out = os.path.abspath(sys.argv[1]).replace("'", "''"), sys.argv[2]
if os.path.exists(out):
    sys.exit(f"{out} exists")

views = {t: f"SELECT * FROM read_parquet('{data}/tpch_sf10/{t}/*.parquet')" for t in ["lineitem", "orders"]}
for t in ["customer", "part", "partsupp", "supplier", "nation", "region"]:
    views[t] = f"SELECT * FROM read_parquet('{data}/tpch_sf10/{t}.parquet')"
views["inventory"] = f"SELECT * FROM read_parquet('{data}/messy/warehouse/Inventory.parquet')"
views["customers_export"] = f"SELECT * FROM read_csv('{data}/messy/crm/customers_export.csv')"
# The columns of the monthly files differ. As for the other servers, nothing is done about it.
views["orders_monthly"] = f"SELECT * FROM read_csv('{data}/messy/orders_monthly/*.csv')"
views["tickets"] = f"SELECT * FROM read_json('{data}/messy/support/tickets.jsonl')"
# The view of eval/SPEC.md.
views["hits"] = f"""SELECT * REPLACE (DATE '1970-01-01' + CAST("EventDate" AS INTEGER) AS "EventDate")
FROM read_parquet('{data}/hits/hits_*.parquet', binary_as_string = true)"""

con = duckdb.connect(out)
for name, sql in views.items():
    try:
        con.execute(f"CREATE VIEW {name} AS {sql}")
        print("ok   ", name)
    except duckdb.Error as e:
        print("ERROR", name, str(e)[:600])
print("duckdb", duckdb.__version__)
