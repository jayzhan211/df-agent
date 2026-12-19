# Deterministic "messy folder" generator for the df-sandbox M0 eval.
# Input: TPC-H SF10 parquet from `tpchgen-cli parquet -s 10` (lineitem/orders split into 10 parts).
# Usage: python3 gen_messy.py <tpch_sf10_dir> <out_dir>
import sys, os, duckdb, pyarrow as pa, pyarrow.parquet as pq
src, out = sys.argv[1], sys.argv[2]
c = duckdb.connect()
c.execute("SET threads=4")
for t in ["lineitem", "orders"]:
    c.execute(f"CREATE VIEW {t} AS SELECT * FROM read_parquet('{src}/{t}/*.parquet')")
for t in ["customer", "partsupp", "nation"]:
    c.execute(f"CREATE VIEW {t} AS SELECT * FROM read_parquet('{src}/{t}.parquet')")
for d in ["crm", "orders_monthly", "support", "warehouse"]:
    os.makedirs(f"{out}/{d}", exist_ok=True)

# 1) crm/customers_export.csv: header with spaces, money as text, empty segment, two date formats
c.execute(f"""
COPY (
  SELECT c_custkey AS "Customer ID",
         c_name AS "Customer Name",
         n_name AS "Nation",
         CASE WHEN c_custkey % 11 = 0 THEN NULL ELSE c_mktsegment END AS "Segment",
         CASE WHEN c_acctbal < 0 THEN '-$' || printf('%,.2f', -c_acctbal)
              ELSE '$' || printf('%,.2f', c_acctbal) END AS "Account Balance",
         CASE WHEN c_custkey % 2 = 0
              THEN strftime(DATE '2020-01-01' + CAST(c_custkey % 1461 AS INTEGER), '%Y-%m-%d')
              ELSE strftime(DATE '2020-01-01' + CAST(c_custkey % 1461 AS INTEGER), '%m/%d/%Y') END AS "Signup Date"
  FROM customer JOIN nation ON c_nationkey = n_nationkey
  WHERE c_custkey <= 200000
  ORDER BY c_custkey
) TO '{out}/crm/customers_export.csv' (HEADER, DELIMITER ',')
""")

# 2) orders_monthly/1998-MM.csv: schema drift after April (total -> total_usd, + channel)
for m in range(1, 9):
    if m <= 4:
        cols = "o_orderkey AS order_id, o_custkey AS customer_id, o_orderdate AS order_date, o_totalprice AS total, o_orderstatus AS status"
    else:
        cols = ("o_orderkey AS order_id, o_custkey AS customer_id, o_orderdate AS order_date, o_totalprice AS total_usd, o_orderstatus AS status, "
                "CASE o_orderkey % 3 WHEN 0 THEN 'web' WHEN 1 THEN 'store' ELSE 'phone' END AS channel")
    c.execute(f"""COPY (SELECT {cols} FROM orders
        WHERE o_orderdate >= DATE '1998-{m:02d}-01' AND o_orderdate < DATE '1998-{m:02d}-01' + INTERVAL 1 MONTH
        ORDER BY o_orderkey) TO '{out}/orders_monthly/1998-{m:02d}.csv' (HEADER, DELIMITER ',')""")

# 3) support/tickets.jsonl: nested JSON, nullable fields, ISO timestamps as strings (2024 calendar)
c.execute(f"""
COPY (
  SELECT o_orderkey AS ticket_id,
         strftime(TIMESTAMP '2024-01-01 00:00:00' + to_seconds(CAST((o_orderkey * 7919) % 31622400 AS BIGINT)), '%Y-%m-%dT%H:%M:%S') AS opened_at,
         CASE WHEN (o_orderkey // 50) % 5 = 0 THEN NULL
              ELSE strftime(TIMESTAMP '2024-01-01 00:00:00' + to_seconds(CAST((o_orderkey * 7919) % 31622400 + 3600 * (1 + o_orderkey % 72) AS BIGINT)), '%Y-%m-%dT%H:%M:%S') END AS resolved_at,
         o_orderpriority AS priority,
         {{'id': o_custkey, 'tier': CASE WHEN o_totalprice > 300000 THEN 'gold' WHEN o_totalprice > 100000 THEN 'silver' ELSE 'bronze' END}} AS customer,
         list_filter(['billing', 'shipping', 'refund', 'bug'],
                     lambda x, i: (((o_orderkey * 2654435761) % 4294967296) // CAST(pow(2, 16 + i) AS BIGINT)) % 2 = 1) AS tags,
         [{{'from': 'customer', 'body': substr(o_comment, 1, 40)}},
          {{'from': 'agent', 'body': o_clerk}}][1:CAST(1 + ((o_orderkey * 2654435761) % 4294967296) // 65536 % 2 AS INTEGER)] AS messages
  FROM orders WHERE o_orderkey % 50 = 1
  ORDER BY o_orderkey
) TO '{out}/support/tickets.jsonl' (FORMAT JSON)
""")

# 4) warehouse/Inventory.parquet: CamelCase columns plus a lowercase look-alike column
tbl = c.sql("""
  SELECT ps_partkey, ps_suppkey, ps_availqty, ps_supplycost,
         CAST(ps_availqty * (ps_partkey % 10) / 100 AS INTEGER) AS reserved
  FROM partsupp WHERE ps_partkey <= 500000 ORDER BY ps_partkey, ps_suppkey""").to_arrow_table()
tbl = pa.table({
    "PartKey": tbl["ps_partkey"], "SuppKey": tbl["ps_suppkey"],
    "AvailQty": tbl["ps_availqty"], "SupplyCost": tbl["ps_supplycost"],
    "availqty": tbl["reserved"],   # NOT AvailQty: units reserved for open orders
})
pq.write_table(tbl, f"{out}/warehouse/Inventory.parquet")
print("done")
