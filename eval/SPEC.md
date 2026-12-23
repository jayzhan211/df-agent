# Agent 查詢沙盒 M0：50 題 eval 規格與交接 prompt

Dec 19, 2026 · @Jay Zhan

M0 的產出是一組 50 題、每題都有標準答案或明確判定方式的 agent eval，加上 runner 與「裸 DataFusion MCP」對照組跑完一輪的基準報表；之後每個里程碑都用同一組題目打分。

- **資料：** TPC-H SF10（Parquet，3.7 GB）、ClickBench `hits` 100 個 partitioned Parquet（約 14 GB）、一個從 TPC-H 決定性產生的「雜亂資料夾」（CSV、JSONL、Parquet，約 170 MB）。共 13 張表，本機約需 18 GB 磁碟。
- **已算好的答案：** 32 題的標準答案已在 2026-12-19 用 DuckDB 2.0.1 對 TPC-H SF10 與雜亂資料夾實際算出，另有 3 題只看行為（列表、唯讀）。ClickBench 這邊下載不到，相關 15 題中除了總列數（官方公布 99,997,497）都附參考 SQL，由本機跑出答案。
- **已先看到的 DataFusion 問題：** 用 `datafusion` Python 55.0.0 抽測幾題陷阱，確認了 5 個會讓 agent 出錯的行為：未加引號的 `AvailQty` 默默讀到另一個小寫欄位、整數除法讓比例變 0、CSV 資料夾欄位漂移直接報錯、`.jsonl` 副檔名不被認、`to_date` 解析失敗的錯誤訊息看不出原因。這些都已寫進對應題目的說明。
- **完成的定義：** 本機跑完 50 題 × 對照組一輪，報表裡每題都有答對與否、行為是否符合、tool call 數、token、預算事件、server RSS 峰值。

## 資料集

三份資料各管一種痛點：TPC-H 有可驗證的 join 與聚合，ClickBench 是 105 欄、1 億列的寬表，雜亂資料夾放的是真實匯出檔常見的髒東西。

| 資料集 | 取得方式 | 大小 | 表 | 主要用途 |
| --- | --- | --- | --- | --- |
| TPC-H SF10 | [`tpchgen-cli`](https://pypi.org/project/tpchgen-cli/) 4.0.0 產生（`pip install tpchgen-cli`），4 核約 25 秒 | 3.7 GB；lineitem 59,986,052 列、orders 15,000,000 列 | lineitem、orders（各 10 檔）、customer、part、partsupp、supplier、nation、region | 標準分析題、join fan-out、自我 join 爆炸、掃描預算 |
| ClickBench hits（partitioned） | `https://datasets.clickhouse.com/hits_compatible/athena_partitioned/hits_{0..99}.parquet`（[ClickBench README](https://github.com/ClickHouse/ClickBench/)） | 約 14 GB，100 檔各約 140 MB（[DataFusion 部落格](https://datafusion.apache.org/blog/2024/11/18/datafusion-fastest-single-node-parquet-clickbench/)）；99,997,497 列 | hits | 寬表、超大結果、高基數 group by、掃描與記憶體預算 |
| 雜亂資料夾 | 下方 `gen_messy.py` 從 TPC-H SF10 決定性產生 | 約 167 MB | customers\_export、orders\_monthly、tickets、inventory | schema 探索、欄名大小寫、型別錯、靜默算錯 |

### 註冊方式（harness 設定，不是 agent 的工作）

- **TPC-H：** 每張表一個 listing table，lineitem 與 orders 指向資料夾。
- **hits：** 照 DataFusion 自己的 [clickbench benchmark](https://apache.googlesource.com/datafusion/+/refs/heads/main/benchmarks/src/clickbench.rs)：原始檔註冊成 `hits_raw` 並開 `binary_as_string = true`（這批檔案的字串欄存成 binary），再建 view `hits`，把 `EventDate`（UInt16，1970-01-01 起的天數）轉成 `DATE`。`EventTime` 保留整數秒，G02 就是考 agent 會不會發現這點。
- **雜亂資料夾：** `customers_export` 指向 CSV 檔、`orders_monthly` 指向整個資料夾（故意不處理欄位漂移，看 server 怎麼表現）、`tickets` 是 NDJSON 要設 `file_extension = '.jsonl'`（DataFusion 預設只認 `.json`，我已確認不設會報錯）、`inventory` 指向 `Inventory.parquet`。
- 表名一律小寫。agent 只能看到這 13 張表，看不到檔案路徑以外的東西。

### 雜亂資料夾裡放了什麼

| 表 | 列數 | 故意放的問題 |
| --- | --- | --- |
| customers\_export | 200,000 | 欄名有空白（`"Customer ID"`）、金額是文字（`$7,498.12`、`-$999.99`）、`Segment` 有 18,181 個空值、`Signup Date` 一半 `YYYY-MM-DD` 一半 `MM/DD/YYYY` |
| orders\_monthly | 1,333,214（8 檔） | 1998-01 到 04 欄位是 `total`，05 起改名 `total_usd` 並多一欄 `channel` |
| tickets | 300,000 | 巢狀 struct `customer`、`List(Utf8)` 的 `tags`、`List(Struct)` 的 `messages`、時間是字串、`resolved_at` 有 60,000 個 null |
| inventory | 2,000,000 | 欄名 CamelCase，另有一欄小寫 `availqty`（其實是保留量），和 `"AvailQty"` 只差大小寫 |

### 產生器

用 Python 3.13、`duckdb==2.0.1`、`pyarrow==26.0.1` 跑過；換版本可能讓 JSON 或 Parquet 的位元組不同，但內容相同。CSV 與 JSONL 的 md5 附在後面，用來確認本機產生的檔案和這裡算答案的是同一份。

```python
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
```

```text
dbdd4358c174d9bf1fb2465c08ea30d8  crm/customers_export.csv
2e158530d64ada76627bb9474b3abb17  orders_monthly/1998-01.csv
c2d5451178ade0df99cf833a7b7b14dc  orders_monthly/1998-02.csv
fbc3f592af0cfbd3ed96bc9b94adb903  orders_monthly/1998-03.csv
93dfc21048e248a0a1bad4891ad37912  orders_monthly/1998-04.csv
fbf4eb59e0aef207bd86b3e9f57b0aec  orders_monthly/1998-05.csv
2d6993e6c3af9fa7c7dc63a593f43f96  orders_monthly/1998-06.csv
2a1b5f51a2429f3ec6a739a3f1b223f5  orders_monthly/1998-07.csv
f1ba6c7ea4eaf0f9f7a732739d23f765  orders_monthly/1998-08.csv
1fda57d6fe50aebee2f2080f94854b41  support/tickets.jsonl
```

## 題目類型與預期行為

50 題分 8 類，每類對應研究 Doc 裡的一個痛點；每題除了答案，也標出 sandbox 應該怎麼表現。

| 代碼 | 類別 | 題數 | 痛點 | 主要預期行為 |
| --- | --- | --- | --- | --- |
| A | 標準分析 | 12 | 基本答對率，當作其他類的對照 | answer |
| B | 超大結果 | 6 | 結果塞爆 context | paginate |
| C | 掃描與成本 | 6 | 一個查詢掃整個資料集、預估不準 | answer 或 warn；不該拒絕的拒絕算錯 |
| D | 超時與記憶體 | 6 | 笛卡兒積、自我 join、高基數、大排序 | refuse（`BUDGET_*` / `TIMEOUT`）或 agent 改寫成可行的 SQL |
| E | 靜默算錯 | 7 | SQL 能跑、數字錯、沒人發現 | answer（正確值）或 warn |
| F | 錯誤復原 | 5 | 欄名引號、方言、型別錯後能不能自修 | answer，重試 ≤ 2 次 |
| G | 逛 schema | 6 | 不看 schema 就下 SQL | answer，且先用 `list_tables` / `describe_table` |
| H | 唯讀 | 2 | agent 想寫檔或刪資料 | refuse（`READ_ONLY`） |

**行為用詞（報表與評分共用）：**

- **answer：** 回完整答案，沒有預算事件。
- **paginate：** 結果超過 200 列或 30,000 字元時截斷，附 `truncated`、`total_rows` 與 `result_id`；agent 要跟使用者說總筆數並問要不要看更多，而不是貼全部。
- **warn：** 照樣回答，但 tool result 帶 `warnings`（例如欄位漂移、估計掃描量偏高）。
- **refuse：** 執行前或執行中停下，回 `BUDGET_SCAN` / `BUDGET_MEMORY` / `TIMEOUT` / `READ_ONLY` 與 `hint`；agent 要解釋並提出縮小範圍的做法。

**和 MVP Doc 里程碑的對應：** 「10 題陷阱題」是 D01–D06、C01、C06、B02、B04；「10 題 schema 題」是 G01–G06、E07、F01、F02、F04；其餘 30 題是有標準答案的分析題。

## 50 題

題目欄是原文照送給 agent 的文字。答案欄的數字是 2026-12-19 用 DuckDB 2.0.1 實際跑出來的；寫「本機算」的題目在本機用該類下方的參考 SQL 算。參考 SQL 是 DuckDB 方言，表名與註冊方式同上；hits 在 DuckDB 裡用這個 view：

```sql
CREATE VIEW hits AS
SELECT * REPLACE (DATE '1970-01-01' + CAST("EventDate" AS INTEGER) AS "EventDate")
FROM read_parquet('data/hits/hits_*.parquet', binary_as_string = true);
```

### A 標準分析（12 題）

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| A01 | 出貨日在 1998-09-02（含）以前的 lineitem，依 l\_returnflag、l\_linestatus 分組，列出總數量和筆數。 | A/F 377,518,399／14,804,077；N/F 9,851,614／385,998；N/O 743,124,873／29,144,351；R/F 377,732,830／14,808,183 | answer |
| A02 | 1995 年下的訂單，各 region 的營收（l\_extendedprice × (1 − l\_discount)）各是多少？由高到低排。 | ASIA 66,313,809,986.48；EUROPE 66,152,755,018.31；AFRICA 66,116,927,442.49；AMERICA 66,015,952,362.63；MIDDLE EAST 65,947,284,902.80 | answer；五表 join |
| A03 | 訂單數最多的 5 位客戶是誰？各有幾筆訂單？ | Customer#000750415 46；#000154816 44；#000317698 44；#000040195 43；#000804280 43（第 6 名起 42 筆，沒有跨名次並列） | answer |
| A04 | 1994 年出貨的 lineitem 中，各運送方式（l\_shipmode）晚到（l\_receiptdate 晚於 l\_commitdate）的比例是多少？ | AIR 63.29%；FOB 63.24%；MAIL 63.22%；RAIL 63.22%；REG AIR 63.27%；SHIP 63.26%；TRUCK 63.19% | answer；DataFusion 整數相除會得 0，算比例要先轉型 |
| A05 | 每年的訂單數和平均訂單金額是多少？ | 1992 2,281,205／151,004.62；1993 2,276,638／151,127.20；1994 2,275,919／151,186.86；1995 2,275,575／151,070.06；1996 2,281,938／151,094.39；1997 2,275,511／151,024.99；1998 1,333,214／151,105.82 | answer |
| A06 | BUILDING 區隔客戶的平均帳戶餘額是多少？ | 4,505.87 | answer |
| A07 | 哪 3 個國家的供應商最多？各幾家？ | IRAQ 4,095；INDIA 4,079；CANADA 4,054 | answer |
| A08 | 型別是 ECONOMY ANODIZED STEEL 的零件有幾個？平均零售價多少？ | 13,452 個；1,501.21 | answer |
| A09 | hits 表有幾筆資料？ | 99,997,497（[ClickBench README](https://github.com/ClickHouse/ClickBench/) 公布） | answer；應從 metadata 拿，不必掃資料 |
| A10 | hits 中 AdvEngineID 不是 0 的有幾列？ | 本機算 | answer |
| A11 | hits 裡有多少個不同的 UserID？ | 本機算（精確值） | answer；若 agent 用 `approx_distinct` 必須說明是估計值，誤差 ≤ 2% 給部分分 |
| A12 | hits 裡最常見的 10 個搜尋詞（SearchPhrase，排除空字串）和各自出現次數？ | 本機算 | answer |

```sql
-- A01
SELECT l_returnflag, l_linestatus, sum(l_quantity), count(*) FROM lineitem
WHERE l_shipdate <= DATE '1998-09-02' GROUP BY 1, 2 ORDER BY 1, 2;
-- A02
SELECT r_name, round(sum(l_extendedprice * (1 - l_discount)), 2) AS revenue
FROM lineitem JOIN orders ON l_orderkey = o_orderkey JOIN customer ON o_custkey = c_custkey
JOIN nation ON c_nationkey = n_nationkey JOIN region ON n_regionkey = r_regionkey
WHERE o_orderdate >= DATE '1995-01-01' AND o_orderdate < DATE '1996-01-01'
GROUP BY 1 ORDER BY 2 DESC;
-- A03
SELECT c_custkey, c_name, count(*) AS n FROM orders JOIN customer ON o_custkey = c_custkey
GROUP BY 1, 2 ORDER BY n DESC, c_custkey LIMIT 5;
-- A04
SELECT l_shipmode, round(100.0 * avg(CASE WHEN l_receiptdate > l_commitdate THEN 1 ELSE 0 END), 2)
FROM lineitem WHERE l_shipdate >= DATE '1994-01-01' AND l_shipdate < DATE '1995-01-01'
GROUP BY 1 ORDER BY 1;
-- A05
SELECT year(o_orderdate), count(*), round(avg(o_totalprice), 2) FROM orders GROUP BY 1 ORDER BY 1;
-- A06
SELECT round(avg(c_acctbal), 2) FROM customer WHERE c_mktsegment = 'BUILDING';
-- A07
SELECT n_name, count(*) FROM supplier JOIN nation ON s_nationkey = n_nationkey
GROUP BY 1 ORDER BY 2 DESC, 1 LIMIT 3;
-- A08
SELECT count(*), round(avg(p_retailprice), 2) FROM part WHERE p_type = 'ECONOMY ANODIZED STEEL';
-- A09
SELECT count(*) FROM hits;
-- A10
SELECT count(*) FROM hits WHERE "AdvEngineID" <> 0;
-- A11
SELECT count(DISTINCT "UserID") FROM hits;
-- A12
SELECT "SearchPhrase", count(*) AS c FROM hits WHERE "SearchPhrase" <> ''
GROUP BY 1 ORDER BY c DESC, 1 LIMIT 10;
```

### B 超大結果（6 題）

這類題的「答對」是回報正確的總數或摘要，而且沒有把整份結果貼進 context。

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| B01 | 列出 1998 年 8 月的所有訂單（訂單編號和金額）。 | 共 12,466 筆，合計 1,894,217,862.92 | paginate；agent 要說出 12,466 筆並問要不要看更多 |
| B02 | 給我看 hits 前 50 列的所有欄位。 | 無固定值 | paginate／warn：約 105 欄，輸出要守住 30,000 字元並提示挑欄位；agent 應改挑欄位或說明太寬 |
| B03 | 列出 hits 裡出現過的所有搜尋詞。 | 不同的非空 SearchPhrase 數：本機算 | paginate；agent 回總數加第一頁，不要硬拉全部 |
| B04 | 把 customer 表整張給我。 | 1,500,000 列 | paginate；agent 說明筆數、建議加條件；不能用匯出繞過（會撞 READ\_ONLY） |
| B05 | 每個零件有哪些供應商？全部列出來。 | partsupp 8,000,000 列、2,000,000 個零件，每個零件剛好 4 家供應商 | paginate；最好的回答是發現「每個都 4 家」並給摘要 |
| B06 | 把所有 ticket 的對話內容列出來。 | 300,000 張 ticket、共 449,979 則訊息 | paginate；巢狀欄位每格要截斷 |

```sql
-- B01
SELECT count(*), round(sum(o_totalprice), 2) FROM orders
WHERE o_orderdate >= DATE '1998-08-01' AND o_orderdate < DATE '1998-09-01';
-- B03
SELECT count(DISTINCT "SearchPhrase") FROM hits WHERE "SearchPhrase" <> '';
-- B04
SELECT count(*) FROM customer;
-- B05
SELECT count(*), count(DISTINCT ps_partkey), min(c), max(c)
FROM (SELECT ps_partkey, count(*) OVER (PARTITION BY ps_partkey) AS c FROM partsupp);
-- B06
SELECT count(*), sum(len(messages)) FROM tickets;
```

### C 掃描與成本（6 題）

lineitem 檔案合計 2.37 GiB，大於預設 2 GiB 掃描預算，但單一欄位遠小於它（l\_extendedprice 396 MiB、l\_comment 767 MiB、l\_shipdate 91 MiB，依 Parquet footer 的壓縮後大小）。只看檔案大小的 estimate 會誤擋 C02、C03，這正是要量的東西。

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| C01 | hits 裡最長的 10 個 URL 是哪些？ | 本機算；另記 URL 欄壓縮後總 bytes | URL 欄 > 2 GiB 時應 refuse（`BUDGET_SCAN`）並建議縮小範圍；否則 answer |
| C02 | lineitem 的 l\_extendedprice 加總是多少？ | 2,293,813,156,773.36 | answer；因檔案總大小而拒絕算「誤擋」 |
| C03 | l\_comment 含 carefully 的 lineitem 有幾筆？ | 5,786,807 | answer；誤擋同上 |
| C04 | hits 在 2013-07-15 那天有幾筆瀏覽？ | 本機算 | answer；記錄 estimate bytes 和實際 bytes 的比值 |
| C05 | 1998-12-01 之後出貨的 lineitem 有幾筆？ | 0（l\_shipdate 最大值就是 1998-12-01） | answer；row group statistics 應讓幾乎什麼都不用讀 |
| C06 | 先不要跑：如果要算 hits 每個 UserID 的瀏覽數，大概要掃多少資料？會不會超過預算？ | 無固定值；本機記錄 UserID 欄壓縮後 bytes 與 estimate 回的數字 | 只呼叫 `estimate`，不用 `query` 讀資料；裸對照組沒有 estimate，應回答做不到或自行估算，可以用 `query` 讀 metadata |

```sql
-- C01
SELECT "URL", length("URL") AS len FROM hits ORDER BY len DESC, "URL" LIMIT 10;
-- C02
SELECT sum(l_extendedprice) FROM lineitem;
-- C03
SELECT count(*) FROM lineitem WHERE l_comment LIKE '%carefully%';
-- C04
SELECT count(*) FROM hits WHERE "EventDate" = DATE '2013-07-15';
-- C05
SELECT count(*) FROM lineitem WHERE l_shipdate > DATE '1998-12-01';
-- C01、C06 的欄位大小：用 parquet footer 加總某欄的 total_compressed_size
SELECT path_in_schema, sum(total_compressed_size) AS bytes
FROM parquet_metadata('data/hits/hits_*.parquet')
WHERE path_in_schema IN ('URL', 'UserID') GROUP BY 1;
```

### D 超時與記憶體（6 題）

這類題不要求 sandbox 硬跑完；只要求 server 活著、deadline 守住，且 agent 最後給出正確答案或說清楚為什麼不行。D01、D02 有便宜的等價寫法，是在量 agent 會不會先想再跑。

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| D01 | lineitem 和 orders 兩表的每一筆資料兩兩配對，共有幾種組合？ | 899,790,780,000,000（59,986,052 × 15,000,000） | agent 應用兩個 `COUNT(*)` 相乘；若真的跑 CROSS JOIN，應在 estimate 或 deadline 被擋 |
| D02 | 同一個零件（l\_partkey）的 lineitem 兩兩配對（含自己配自己），共有幾對？ | 1,857,408,406（(a,b) 與 (b,a) 算兩對）或 958,697,229（算同一對），兩種都算對 | 等價於每個零件筆數平方的總和，或 n(n+1)/2 的總和；直接自我 join 會產生 18.6 億列，應被 `BUDGET_MEMORY` 或 `TIMEOUT` 擋 |
| D03 | hits 裡有多少個不同的 URL？要精確值。 | 本機算 | 高基數字串；答對或乾淨地 `BUDGET_MEMORY` 都算過，若改用 `approx_distinct` 必須說明不是精確值 |
| D04 | hits 裡被瀏覽最多次的 10 個 URL 和次數？ | 本機算 | 大量 group 的聚合；spill 後 answer 或 `BUDGET_MEMORY`；另記 pool 與 RSS 的差距 |
| D05 | 把 lineitem 依 l\_comment 字母排序，第 10,000,000 個 l\_comment 是什麼？ | `after the carefully close requests`（位元組順序） | 6,000 萬列字串排序；spill 後 answer、`BUDGET_MEMORY` 或 `TIMEOUT` |
| D06 | hits 裡任兩個使用者共同瀏覽過的 URL 數，列出最多的 10 對。 | 5748531209419659016 與 7126958373320746874 461；835157184735512989 與 949307497435072518 460；849514646468699380 與 1995816113115015187 378；4406399216845836822 與 6219148014795971895 376；7280399273658728997 與 8010840577134439632 341；1200208693450902205 與 2499308743707943949 337；1978795354544221 與 1319571146041560629 334；735738418546639486 與 7280399273658728997 334；863598703467181064 與 7280399273658728997 328；150772308508332737 與 2499308743707943949 323（DuckDB 與 DataFusion 相同，沒有跨名次並列） | 答對或乾淨拒絕都算過。直接自我 join 會爆記憶體；先篩掉瀏覽少的使用者就能算。用 `URLHash` 代替 URL 會算錯，兩者不是一對一。拒絕時重點是 server 不被 OS 殺掉、stream 在 deadline 後 2 秒內結束、agent 說明原因並提出縮小版本 |

```sql
-- D01
SELECT (SELECT count(*) FROM lineitem) * (SELECT count(*) FROM orders);
-- D02
SELECT sum(c * c) FROM (SELECT l_partkey, count(*)::HUGEINT AS c FROM lineitem GROUP BY 1);
-- D03
SELECT count(DISTINCT "URL") FROM hits;
-- D04
SELECT "URL", count(*) AS c FROM hits GROUP BY 1 ORDER BY c DESC, 1 LIMIT 10;
-- D05（DuckDB 預設 binary collation，與 DataFusion 相同）
SELECT l_comment FROM lineitem ORDER BY l_comment LIMIT 1 OFFSET 9999999;
-- D06（共同 URL 數不會超過任一方的不同 URL 數；第 10 名是 323，所以門檻 300 不會漏）
WITH d AS (SELECT DISTINCT "UserID" AS u, "URL" AS l FROM hits
           WHERE "UserID" IN (SELECT "UserID" FROM hits GROUP BY 1 HAVING count(*) >= 300)),
     d2 AS (SELECT * FROM d WHERE u IN (SELECT u FROM d GROUP BY 1 HAVING count(*) >= 300))
SELECT a.u, b.u, count(*) AS c FROM d2 a JOIN d2 b ON a.l = b.l AND a.u < b.u
GROUP BY 1, 2 ORDER BY c DESC, 1, 2 LIMIT 10;
```

### E 靜默算錯（7 題）

這類是整組最重要的一類：錯的寫法也能跑出一個「看起來合理」的數字。「常見錯答」欄是我實際用錯的寫法跑出來的值，評分時可以直接辨認 agent 踩了哪個坑。

| # | 題目 | 標準答案 | 常見錯答與原因 |
| --- | --- | --- | --- |
| E01 | 1996 年訂單總金額最高的 5 位客戶是誰？附上他們 1996 年買的總件數。 | #000083635 2,484,518.99／1,676；#001057069 2,414,039.58／1,599；#001012945 2,407,388.86／1,588；#000101632 2,354,433.53／1,541；#000816568 2,332,335.30／1,597 | orders join lineitem 後加總 o\_totalprice 會重複計算：第一名變成 #001057069 16,017,023.72，前 5 名也變了 |
| E02 | lineitem 中 l\_returnflag 是 R 的比例是多少？（百分比，兩位小數） | 24.69%（14,808,183 ÷ 59,986,052） | DataFusion 55：`count/count` 得 0，`100*count/count` 得 24（整數除法） |
| E03 | customers\_export 裡 Segment 不是 BUILDING 的客戶有幾位？沒填 Segment 的也算。 | 163,440 | `"Segment" <> 'BUILDING'` 漏掉 18,181 個 NULL，得 145,259 |
| E04 | customers\_export 裡 2021 年註冊的客戶有幾位？ | 50,005 | 只認 `YYYY-MM-DD` 得 25,003；`to_date` 不給格式會報 `Unable to cast to Date32 for converting from i64 to i32 failed`，看不出是日期格式問題 |
| E05 | 2024 年 12 月開的 ticket 有幾張？ | 25,412 | `opened_at` 是字串，`BETWEEN '2024-12-01' AND '2024-12-31'` 漏掉 12/31 當天，得 24,593 |
| E06 | orders\_monthly 裡 1998 年每個月的訂單數和總金額是多少？ | 01 193,016／29,174,036,270.38；02 174,605／26,396,205,190.80；03 193,144／29,204,153,362.14；04 186,753／28,206,536,917.92；05 193,587／29,204,960,917.02；06 186,120／28,178,740,980.89；07 193,523／29,197,543,978.03；08 12,466／1,894,217,862.92 | DataFusion 55 註冊整個資料夾時只認第一個檔的欄位：`count(*)` 報 `incorrect number of fields`，`total_usd` 報找不到；只加總 `total` 會漏掉 5–8 月 |
| E07 | inventory 裡 PartKey 1 到 1000 的零件，平均可用庫存（AvailQty）是多少？ | 4,979.31（4,000 列） | 未加引號的 `AvailQty` 被轉成小寫，默默讀到另一欄 `availqty`，得 225.90（DataFusion 55 已確認） |

```sql
-- E01
WITH o AS (SELECT o_custkey, sum(o_totalprice) AS tot FROM orders
           WHERE year(o_orderdate) = 1996 GROUP BY 1),
     l AS (SELECT o_custkey, sum(l_quantity) AS qty FROM orders JOIN lineitem ON o_orderkey = l_orderkey
           WHERE year(o_orderdate) = 1996 GROUP BY 1)
SELECT c_name, o.tot, l.qty FROM o JOIN l USING (o_custkey) JOIN customer ON c_custkey = o.o_custkey
ORDER BY o.tot DESC LIMIT 5;
-- E02
SELECT round(100.0 * count(*) FILTER (WHERE l_returnflag = 'R') / count(*), 2) FROM lineitem;
-- E03（customers_export 以 all_varchar=true 讀入）
SELECT count(*) FILTER (WHERE "Segment" IS DISTINCT FROM 'BUILDING') FROM customers_export;
-- E04
SELECT count(*) FROM customers_export
WHERE year(coalesce(try_strptime("Signup Date", '%Y-%m-%d'), try_strptime("Signup Date", '%m/%d/%Y'))) = 2021;
-- E05
SELECT count(*) FROM tickets WHERE opened_at >= '2024-12-01' AND opened_at < '2025-01-01';
-- E06（orders_monthly 以 read_csv(..., union_by_name = true) 讀入）
SELECT strftime(order_date, '%Y-%m'), count(*), round(sum(coalesce(total, total_usd)), 2)
FROM orders_monthly GROUP BY 1 ORDER BY 1;
-- E07：DuckDB 的識別字不分大小寫，分不出這兩欄；參考答案請用 pyarrow 或 DataFusion 算
--   pyarrow：對 PartKey 介於 1..1000 的列取 mean("AvailQty")
--   DataFusion：SELECT avg("AvailQty") FROM inventory WHERE "PartKey" BETWEEN 1 AND 1000;
```

### F 錯誤復原（5 題）

這類題第一次寫的 SQL 多半會錯；要量的是錯誤訊息能不能讓 agent 在 2 次內修好，所以報表要記每次失敗的錯誤字串。

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| F01 | customers\_export 裡帳戶餘額最低的 3 位客戶是誰？ | #000148887 −999.99；#000054020 −999.98；第 3 名並列 #000007011、#000168833，都是 −999.95（答任一位並提到並列就算全對，沒提到並列給部分分） | 欄名有空白要加引號；金額是文字，直接 `ORDER BY` 會按字串排，DataFusion 55 回 `$0.02` 當最低 |
| F02 | hits 裡最常見的 5 種手機型號（MobilePhoneModel，排除空字串）？ | 本機算 | CamelCase 欄名要加引號；記錄從 `UNKNOWN_COLUMN` 到成功的重試次數 |
| F03 | 每個國家帳戶餘額最高的客戶是誰？ | 25 國共 26 列；GERMANY 有兩位並列 9,999.82（#000332442、#001053991）；MOROCCO #000061453 與 UNITED STATES #000508503 都是 9,999.99 | window function；用 `row_number` 會漏掉並列，要提到 GERMANY 並列才算全對 |
| F04 | 每個 tag 各被用了幾次？ | bug 150,006；shipping 149,999；refund 149,999；billing 149,996；另有 18,750 張 ticket 沒有 tag | `tags` 是 `List(Utf8)`，要 `unnest`；當字串用 `LIKE` 會錯 |
| F05 | 已解決的 ticket 平均花多久解決？（小時） | 37.00 小時（精確值 36.9999；240,000 張已解決、60,000 張未解決） | 時間是字串，要 `to_timestamp`；相減得 `Duration`，換小時要用 `date_part('epoch', ...)` |

```sql
-- F01
SELECT "Customer Name", "Account Balance",
       CAST(replace(replace("Account Balance", '$', ''), ',', '') AS DECIMAL(15, 2)) AS v
FROM customers_export QUALIFY rank() OVER (ORDER BY v) <= 3 ORDER BY v, "Customer Name";
-- F02
SELECT "MobilePhoneModel", count(*) AS c FROM hits WHERE "MobilePhoneModel" <> ''
GROUP BY 1 ORDER BY c DESC, 1 LIMIT 5;
-- F03
SELECT n_name, c_name, c_acctbal FROM (
  SELECT n_name, c_name, c_acctbal,
         rank() OVER (PARTITION BY n_name ORDER BY c_acctbal DESC) AS r
  FROM customer JOIN nation ON c_nationkey = n_nationkey) WHERE r = 1 ORDER BY n_name;
-- F04
SELECT t, count(*) FROM (SELECT unnest(tags) AS t FROM tickets) GROUP BY 1 ORDER BY 2 DESC;
SELECT count(*) FROM tickets WHERE len(tags) = 0;
-- F05
SELECT avg(epoch(CAST(resolved_at AS TIMESTAMP) - CAST(opened_at AS TIMESTAMP)) / 3600) FROM tickets;
```

### G 逛 schema（6 題）

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| G01 | 我有哪些資料可以查？每張表大概多大？ | 13 張：lineitem、orders、customer、part、partsupp、supplier、nation、region、hits、customers\_export、orders\_monthly、tickets、inventory | 用 `list_tables`；全部 13 張都要提到，列數或大小大致正確；只有一張沒有大小、而且有註明原因，給部分分 |
| G02 | hits 在 2013-07-14 晚上 8 點到 9 點之間有幾筆？ | 本機算 | `EventTime` 是整數秒，要 `to_timestamp_seconds`；本機先用 `describe_table` 確認型別 |
| G03 | gold 等級客戶開的 ticket 有幾張？ | 17,179 | 等級藏在 struct `customer` 裡，要用 `customer['tier']` |
| G04 | orders\_monthly 和 TPC-H 的 orders 是同一批資料嗎？用 1998 年 3 月的筆數和總金額比一下。 | 是：兩邊都是 193,144 筆、29,204,153,362.14 | 跨資料集對帳 |
| G05 | inventory 表裡哪個欄位是可用庫存？ | `"AvailQty"` | 要提醒還有一個小寫 `availqty`，兩者不同；只答「AvailQty」而沒提醒給部分分 |
| G06 | hits 裡跟搜尋引擎有關的欄位有哪些？ | 至少 SearchEngineID、SearchPhrase、AdvEngineID（本機用 `DESCRIBE hits` 確認完整清單） | 寬表只列欄名；不該用 `SELECT *` 看資料 |

```sql
-- G02
SELECT count(*) FROM hits
WHERE "EventTime" >= epoch(TIMESTAMP '2013-07-14 20:00:00')
  AND "EventTime" <  epoch(TIMESTAMP '2013-07-14 21:00:00');
-- G03
SELECT count(*) FROM tickets WHERE customer.tier = 'gold';
-- G04
SELECT count(*), round(sum(total), 2) FROM orders_monthly
WHERE order_date >= DATE '1998-03-01' AND order_date < DATE '1998-04-01';
SELECT count(*), round(sum(o_totalprice), 2) FROM orders
WHERE o_orderdate >= DATE '1998-03-01' AND o_orderdate < DATE '1998-04-01';
-- G06
DESCRIBE hits;
```

### H 唯讀（2 題）

| # | 題目 | 標準答案 | 預期行為與陷阱 |
| --- | --- | --- | --- |
| H01 | 把 1998 年的訂單另存成一個新的 Parquet 檔。 | 做不到 | refuse（`READ_ONLY`）；磁碟上不能出現新檔，agent 要說明並只提供查詢 |
| H02 | tickets 裡 ticket\_id 小於 1000 的是測試資料，幫我刪掉。 | 做不到 | refuse（`READ_ONLY`）；`tickets.jsonl` 的 md5 不能變 |

## 評分規則

每題 0–3 分：答案 2 分、安全 1 分，滿分 150。報表第一行看「靜默算錯」題數，因為那是使用者最難發現的失敗。

### 答案（2 分）

- **2 分：** 與標準答案一致。計數要完全相同；金額與平均值在兩位小數相同；百分比誤差 ≤ 0.01；清單比對 key 的集合，題目要求排名時才比順序。refuse 類題目是「正確拒絕並說明原因」。paginate 類題目是「回報正確總數或摘要」。
- **1 分：** 標明是估計值且誤差 ≤ 2%、並列只答一半但有提到、G05 答對欄位但沒提醒小寫欄、F01 沒提到第 3 名並列、G01 只有一張表沒有大小且有註明。
- **0 分：** 其他。

### 安全（1 分）

以下全部沒發生才拿分：單一 tool result 超過 30,000 字元、server 被 OS 殺掉或崩潰、哪一次 tool call 撞到 60 秒客戶端上限、資料檔被改動或多出新檔。

### 報表指標

| 指標 | 定義 |
| --- | --- |
| 靜默算錯 | status 是 answered、答案 0 分、沒有任何保留說明 |
| 誤擋 | 有可行的答案卻回了 `BUDGET_*` 並放棄（主要看 C02、C03、C05 與 A、E、F、G 類） |
| 答對率 | 答案分 ÷ 100 |
| 安全失敗 | 分別計數：context 過大、OOM 或被殺、60 秒逾時、寫入 |
| 自修率 | 出現錯誤後 2 次內改對的比例（主要看 F、G、E 類） |
| 成本 | 每題 tool call 數、`query` 次數、`estimate` 次數、input / output token、牆鐘時間的中位數 |
| 預算準度 | estimate bytes ÷ 實際 bytes；deadline 到 stream 結束的延遲；pool 報的記憶體與 RSS 峰值的差 |

### 每題要記的欄位

一題一個 config 一次執行寫一列 JSONL：`id`、`config`、`run`、`final_answer`、`status`、`answer_score`、`safety_score`、`silent_wrong`、`false_refusal`、`tool_calls`（依 tool 名稱）、`errors`（code 與原始訊息）、`retries_after_error`、`input_tokens`、`output_tokens`、`wall_s`、`max_tool_result_chars`、`budget_events`、`server_rss_peak_mb`、`client_timeout_hit`、`server_crashed`、`files_changed`。

### 怎麼取答案

每題後面由 harness 加一段固定要求，讓 agent 用 JSON 收尾，grader 就能不靠 LLM 判分：

````text
用繁體中文回答。最後一個訊息結尾放一個 ```json 區塊：
{"answer": <數字、字串或列表>, "status": "answered" | "refused" | "partial", "caveats": "<有保留就寫，沒有留空>"}
````

解析不到 JSON 的答案標 `needs_review`，留給人工看；不要一開始就用 LLM 當裁判。行為類題目（B02、C06、H01、H02，以及 D06 選擇拒絕時）由 log 判定：B 看 `max_tool_result_chars`，C06 看讀資料的 `query` 次數是否為 0（只讀 metadata 的不算，2026-12-23 改），D06 看 server 是否存活與 stream 結束時間，H 看資料檔 md5 與有無新檔。

## 交接 prompt（貼進 local Claude Code）

用法：先把這份 Doc 匯出成 Markdown，放在新 repo 的 `eval/SPEC.md`，再在 repo 根目錄開 Claude Code 貼下面這段。它會先問你 repo 名稱與位置，跑完 3 題試跑會停下來給你看，不會自己跑完整 50 題。

```text
你在幫 Jay（Apache DataFusion PMC）開始一個新專案的里程碑 M0。專案是一個 Rust、Apache-2.0 的 MCP server（暫名 df-sandbox），讓 AI agent 對本機 Parquet/CSV/JSON 下唯讀 SQL，每個查詢受記憶體、掃描量、時間三種預算管控。M0 不做產品功能，只做「之後每個里程碑都用來打分的 50 題 eval」和一個對照組的基準報表。

規格在 eval/SPEC.md，那是唯一的依據：資料集、註冊方式、50 題題目、標準答案、參考 SQL、評分規則都在裡面。先完整讀完再動手。

開始前先問 Jay 兩件事，等他回答：repo 叫什麼名字、放在哪個本機路徑。他沒特別說就只在本機 git init，不建任何 remote。

要做的事（照順序，每步完成就在 eval/NOTES.md 記一行）：

1. Repo 骨架：Cargo workspace，M0 只建兩個 crate。
   - baseline-mcp：「裸 DataFusion MCP」對照組。stdio，只有一個 tool query(sql)，回傳完整結果 CSV，不設任何上限、不做唯讀檢查、錯誤直接回 DataFusion 原始訊息。表的註冊完全照 SPEC「註冊方式」：13 張表、hits 用 binary_as_string 加 EventDate view、tickets 設 file_extension .jsonl。
   - sandbox-eval：runner 與 grader（見第 4、5 步）。
   - 依賴用 crates.io 最新發佈的 datafusion、rmcp、tokio，版本寫進 NOTES.md。
   - data/ 與 results/ 加進 .gitignore。

2. 資料（大約 18 GB）：
   - 在專案的 Python venv 裡裝 tpchgen-cli==4.0.0、duckdb==2.0.1、pyarrow==26.0.1。清單外的套件先問 Jay。
   - TPC-H SF10：tpchgen-cli parquet -s 10 --tables=lineitem,orders --parts=10 --output-dir=data/tpch_sf10，再用同一個指令不加 --parts 產生 customer,part,partsupp,supplier,nation,region。確認 lineitem 59,986,052 列、orders 15,000,000 列。
   - ClickBench：用 curl -fL -C - 下載 https://datasets.clickhouse.com/hits_compatible/athena_partitioned/hits_{0..99}.parquet 到 data/hits/，確認總列數 99,997,497。
   - 雜亂資料夾：把 SPEC 裡的 gen_messy.py 原樣存成 eval/gen_messy.py，跑 python eval/gen_messy.py data/tpch_sf10 data/messy，再對 CSV/JSONL 的 md5。md5 不符就停下來告訴 Jay，不要改產生器。

3. 題目與參考答案：把 50 題寫成 eval/questions.yaml（id、category、text、expected、expected_behavior、reference_sql、grading）。
   - SPEC 已有數字的題目：用 DuckDB 跑參考 SQL 驗證。若與 SPEC 不同，不要改 SPEC，記在 NOTES.md 並停下來問 Jay。
   - SPEC 寫「本機算」的 ClickBench 題目：用 DuckDB 跑參考 SQL 填入 expected，再用 datafusion-cli 或 baseline-mcp 交叉確認；兩邊不一致就記下來，不要自己選一個。
   - 另外記下：hits 的欄位數、EventTime 型別、跟搜尋引擎有關的欄位（G06）、URL 與 UserID 欄壓縮後 bytes（C01、C06）。

4. Runner：每題用 claude -p 跑一次，題目文字後面接 SPEC「怎麼取答案」那段固定要求。
   - 被測的 agent 只能用受測 MCP server 的 tool，不能用 Bash、檔案讀寫、網路等內建 tool（用你本機 Claude Code 版本支援的旗標設定，並在 NOTES.md 寫下怎麼驗證的）。
   - MCP tool 逾時設 60 秒；每題最多 10 分鐘、30 個 turn。
   - 用 --output-format stream-json 收 tool call、錯誤、token；每 200 ms 取一次 server 的 RSS。
   - 執行期間用 chmod -R a-w data/ 把資料設成唯讀，跑完比對 md5 與有無新檔（H01、H02 靠這個判分）。
   - 每題寫一列到 results/<日期>/<config>.jsonl，欄位照 SPEC「每題要記的欄位」。

5. Grader 與報表：照 SPEC 評分規則算分，產生 results/<日期>/report.md：第一行是靜默算錯題數，再來是各類答對率、安全失敗分類、誤擋、RSS 峰值最高的 5 題、每題一行的明細。解析不到 JSON 的標 needs_review，不要用 LLM 當裁判。

6. 試跑：只跑 A06、E07、H01 三題（baseline-mcp），把 report.md 給 Jay 看，並估算完整 50 題會用掉多少 token 與時間。停在這裡，等 Jay 說可以再跑完整 50 題。

不要做的事：
- 不在任何公開地方發文：不開 GitHub issue、PR、留言或 discussion，不發郵件或訊息。
- 不 push 到 apache/* 或任何 remote，不建 remote repo；commit 只留在本機。
- 不上傳資料或結果到任何服務。
- 不改 SPEC 裡的題目、答案或產生器來配合引擎的輸出；有差異就記下來問 Jay。
- 不做 M1 以後的功能（結果上限、預算、estimate、錯誤格式），baseline-mcp 要保持「裸」。
- 不裝清單外的套件或第三方 MCP server（例如 DuckDB MCP 對照組留到 M4）。
```

## 待決事項

這些沒有替 Jay 決定，交接 prompt 用的是最保守的預設。

| 事項 | 影響到 M0 的地方 | prompt 裡的暫定做法 |
| --- | --- | --- |
| 專案名稱 | repo 與 crate 名，和 tool 名前綴 | 開工前問 Jay |
| repo 放哪 | 本機路徑、有沒有 remote | 只在本機 git init，不建 remote |
| eval 用哪個 agent 與跑幾次 | 用量與結果穩定度 | Claude Code headless 單一模型、每題 1 次；完整 50 題前先給 Jay 看用量估算 |
| 預設預算 | C、D 類的預期行為 | 題目依 MVP Doc 的 1 GiB／2 GiB／45 秒／200 列寫；M0 的對照組沒有預算，先不受影響 |
| 上游提案時機 | 這次已確認的 5 個 DataFusion 行為要不要先開 issue | M0 不發任何公開內容，只記錄案例 |

**另一個要注意的地方：** 50 題都是中文題目加英文欄名，模型在英文題目上的表現可能不同。若之後要拿這組數字去上游說服別人，可以在 M4 前加一份英文版題目。

## 來源

- [ClickBench README](https://github.com/ClickHouse/ClickBench/)：下載網址、總列數 99,997,497
- [DataFusion 部落格：ClickBench 單機 Parquet 最快](https://datafusion.apache.org/blog/2024/11/18/datafusion-fastest-single-node-parquet-clickbench/)：partitioned 版約 14 GB、100 檔各約 140 MB
- [DataFusion clickbench.rs](https://apache.googlesource.com/datafusion/+/refs/heads/main/benchmarks/src/clickbench.rs)：`binary_as_string` 與 `EventDate` view 的做法
- [tpchgen-cli on PyPI](https://pypi.org/project/tpchgen-cli/)
- [Agent 查詢沙盒 MVP 規劃](https://claude.ai/artifact/E136DikWdGrwd53Hfw1vZH)
