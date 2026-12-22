use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;

use crate::{Error, MAX_REPLY_CHARS, MAX_ROWS, Result, Sandbox};

/// A folder with these files, opened with this config.
async fn sandbox(files: &[(&str, &str)], config: &str) -> (TempDir, Sandbox) {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    let config = write_config(dir.path(), config);
    let sandbox = Sandbox::open(&config, dir.path()).await.unwrap();
    (dir, sandbox)
}

fn write_config(dir: &Path, config: &str) -> std::path::PathBuf {
    let path = dir.join("df-agent.toml");
    std::fs::write(&path, config).unwrap();
    path
}

const PEOPLE: &str = "id,\"Full Name\",note\n1,Ann,\n2,\"Bo, Jr\",x\n";

async fn people() -> (TempDir, Sandbox) {
    let config = "[[table]]\nname = \"people\"\npath = \"people.csv\"\n";
    sandbox(&[("people.csv", PEOPLE)], config).await
}

fn summary(blocks: &[String]) -> Value {
    serde_json::from_str(&blocks[0]).unwrap()
}

fn chars(blocks: &[String]) -> usize {
    blocks.iter().map(|b| b.chars().count()).sum()
}

#[tokio::test]
async fn writes_and_session_changes_are_refused() {
    let (dir, sandbox) = people().await;
    let before = std::fs::read_dir(dir.path()).unwrap().count();
    let out = dir.path().join("out.parquet").display().to_string();
    for sql in [
        format!("COPY people TO '{out}'"),
        format!("COPY (SELECT 1) TO '{out}' STORED AS PARQUET"),
        format!("EXPLAIN ANALYZE COPY people TO '{out}'"),
        format!("EXPLAIN COPY people TO '{out}'"),
        format!("CREATE EXTERNAL TABLE t STORED AS CSV LOCATION '{out}'"),
    ]
    .iter()
    .map(String::as_str)
    .chain([
        "INSERT INTO people SELECT * FROM people",
        "INSERT INTO nowhere VALUES (1)",
        "EXPLAIN ANALYZE INSERT INTO people SELECT * FROM people",
        "WITH a AS (SELECT 1) INSERT INTO people SELECT * FROM a",
        "UPDATE people SET id = 1",
        "DELETE FROM people",
        "delete from people where id < 1000;",
        "TRUNCATE TABLE people",
        "MERGE INTO people USING people p ON people.id = p.id WHEN MATCHED THEN DELETE",
        "CREATE TABLE t AS SELECT 1",
        "CREATE TABLE t (a INT)",
        "CREATE VIEW v AS SELECT 1",
        "CREATE SCHEMA s",
        "CREATE DATABASE d",
        "CREATE INDEX i ON people (id)",
        "CREATE FUNCTION f(INT) RETURNS INT RETURN $1",
        "SELECT * INTO t FROM people",
        "DROP TABLE people",
        "DROP VIEW people",
        "ALTER TABLE people ADD COLUMN a INT",
        "GRANT SELECT ON people TO me",
        "SET datafusion.execution.target_partitions = 1",
        "RESET datafusion.execution.target_partitions",
        "PREPARE p AS SELECT 1",
        "BEGIN",
        "SELECT 1; DROP TABLE people",
    ]) {
        match sandbox.query(sql).await {
            Err(e @ Error::ReadOnly) => {
                let reply: Value = serde_json::from_str(&e.to_reply()).unwrap();
                assert_eq!(reply["error"]["code"], "READ_ONLY");
            }
            other => panic!("{sql}: {other:?}"),
        }
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), before);
    let text = std::fs::read_to_string(dir.path().join("people.csv")).unwrap();
    assert_eq!(text, PEOPLE);
    assert!(sandbox.query("SELECT * FROM people").await.is_ok());
}

#[tokio::test]
async fn reads_are_allowed() {
    let (_dir, sandbox) = people().await;
    for sql in [
        "SELECT 1",
        "SELECT * FROM people;",
        "WITH a AS (SELECT 1 AS x) SELECT * FROM a UNION ALL SELECT 2",
        "(SELECT 1) ORDER BY 1",
        "VALUES (1), (2)",
        "SHOW TABLES",
        "SHOW COLUMNS FROM people",
        "SHOW datafusion.execution.target_partitions",
        "DESCRIBE people",
        "EXPLAIN SELECT 1",
        "EXPLAIN ANALYZE SELECT count(*) FROM people",
        "SELECT count(*) FROM information_schema.columns",
    ] {
        let reply = sandbox.query(sql).await;
        assert!(reply.is_ok(), "{sql}: {reply:?}");
    }
    for sql in ["", "SELECT 1; SELECT 2", "SELECT * FROM '/etc/hosts'"] {
        assert!(sandbox.query(sql).await.is_err(), "{sql}");
    }
}

#[tokio::test]
async fn rows_are_limited() {
    let (_dir, sandbox) = people().await;
    let rows = |n| format!("SELECT * FROM generate_series(1, {n}) ORDER BY 1");

    let full = sandbox.query(&rows(MAX_ROWS)).await.unwrap();
    assert_eq!(summary(&full)["truncated"], false);
    assert_eq!(summary(&full)["total_rows"], MAX_ROWS);
    assert_eq!(full[1].lines().count(), MAX_ROWS + 1);

    let cut = sandbox.query(&rows(1_000_000)).await.unwrap();
    assert_eq!(summary(&cut)["truncated"], true);
    assert_eq!(summary(&cut)["returned_rows"], MAX_ROWS);
    assert_eq!(summary(&cut)["total_rows"], ">= 201");
    assert_eq!(cut[1].lines().last(), Some("200"));
}

#[tokio::test]
async fn replies_fit_in_the_character_limit() {
    let (_dir, sandbox) = people().await;
    let wide: Vec<_> = (0..500)
        .map(|i| format!("repeat('值', 300) AS \"{} {i}\"", "n".repeat(100)))
        .collect();
    for sql in [
        "SELECT repeat('值,', 1000) a, repeat('\"', 1000) b, value FROM generate_series(1, 500)"
            .to_string(),
        format!("SELECT {}", wide.join(", ")),
        format!("EXPLAIN SELECT {}", wide.join(", ")),
        // The error repeats the name.
        format!("SELECT {} FROM people", "x".repeat(100_000)),
    ] {
        let reply = match sandbox.query(&sql).await {
            Ok(blocks) => blocks,
            Err(e) => vec![e.to_reply()],
        };
        let start: String = sql.chars().take(60).collect();
        assert!(chars(&reply) <= MAX_REPLY_CHARS, "{start}");
        assert!(chars(&reply) > 100, "{start}");
    }
}

#[tokio::test]
async fn cells_are_cut_and_quoted() {
    let (_dir, sandbox) = people().await;
    let sql = "SELECT repeat('é', 250) a, '' b, NULL c, CAST(NULL AS INT) d, 'x,\"y' e, [1, 2] f";
    let reply = sandbox.query(sql).await.unwrap();
    let expected = format!(
        "a,b,c,d,e,f\n{}…[+50 chars],\"\",,,\"x,\"\"y\",\"[1, 2]\"\n",
        "é".repeat(200)
    );
    assert_eq!(reply[1], expected);
    let hint = summary(&reply)["hint"].to_string();
    assert!(hint.contains("1 cells were cut"), "{hint}");
}

#[tokio::test]
async fn tables_are_listed_and_described() {
    let files = [
        ("people.csv", PEOPLE),
        (
            "t/a.jsonl",
            "{\"id\": 1, \"tag\": {\"x\": 2}}\n{\"id\": 2}\n",
        ),
    ];
    let config = r#"
        [[table]]
        name = "people"
        path = "people.csv"
        [[table]]
        name = "events"
        path = "t"
        [[table]]
        name = "secret"
        path = "people.csv"
        hidden = true
        [[view]]
        name = "Names"
        sql = 'SELECT "Full Name" FROM secret'
    "#;
    let (_dir, sandbox) = sandbox(&files, config).await;

    let list = sandbox.list_tables().await.unwrap();
    let lines: Vec<_> = list[1].lines().collect();
    let size = PEOPLE.len();
    assert_eq!(lines[1], format!("people,csv,people.csv,1,{size},"));
    assert!(lines[2].starts_with("events,json,t,1,"));
    assert_eq!(lines[3], format!("\"\"\"Names\"\"\",view,,1,{size},"));
    assert_eq!(lines.len(), 4, "the hidden table is not listed");
    assert!(sandbox.query("SELECT * FROM secret").await.is_err());

    let people = sandbox.describe_table("people", &[]).await.unwrap();
    assert_eq!(summary(&people)["rows"], Value::Null);
    assert!(people[1].contains("\"Full Name\" Utf8"), "{}", people[1]);
    assert!(
        people[2].ends_with("1,Ann,\n2,\"Bo, Jr\",x\n"),
        "{people:?}"
    );

    for name in ["Names", "\"Names\""] {
        let column = ["full name".to_string()];
        let view = sandbox.describe_table(name, &column).await.unwrap();
        assert!(
            view[2].ends_with("Full Name\nAnn\n\"Bo, Jr\"\n"),
            "{view:?}"
        );
    }
    assert!(sandbox.describe_table("nope", &[]).await.is_err());
    let unknown = ["nope".to_string()];
    assert!(sandbox.describe_table("people", &unknown).await.is_err());
}

#[tokio::test]
async fn wide_tables_show_samples_only_for_named_columns() {
    let names: Vec<_> = (0..2_000).map(|i| format!("column_{i}")).collect();
    let values: Vec<_> = (0..2_000).map(|i| i.to_string()).collect();
    let csv = format!("{}\n{}\n", names.join(","), values.join(","));
    let config = "[[table]]\nname = \"wide\"\npath = \"wide.csv\"\n";
    let (_dir, sandbox) = sandbox(&[("wide.csv", &csv)], config).await;

    let all = sandbox.describe_table("wide", &[]).await.unwrap();
    assert_eq!(all.len(), 2);
    assert!(chars(&all) <= MAX_REPLY_CHARS);
    let one = sandbox
        .describe_table("wide", &["column_1999".into()])
        .await
        .unwrap();
    assert!(one[2].ends_with("column_1999\n1999\n"), "{one:?}");
}

const DRIFT: &str = r#"
    [[table]]
    name = "sales"
    path = "sales"
    [[view]]
    name = "all_sales"
    sql = "SELECT coalesce(total, total_usd) AS total FROM sales"
"#;

#[tokio::test]
async fn csv_files_with_different_columns_are_matched_by_name() {
    let files = [
        ("sales/1.csv", "id,total\n1,10\n2,20\n"),
        // The same columns in another order, and an integer column.
        ("sales/2.csv", "total,id\n30,3\n"),
        ("sales/3.csv", "id,total_usd,channel\n4,40.5,web\n"),
        ("sales/4.csv", ""),
    ];
    let (_dir, sandbox) = sandbox(&files, DRIFT).await;

    let sql = "SELECT count(*), sum(id), sum(total), sum(total_usd), count(channel) FROM sales";
    let reply = sandbox.query(sql).await.unwrap();
    assert_eq!(reply[1].lines().nth(1), Some("4,10,60,40.5,1"));
    let warning = summary(&reply)["warnings"][0].as_str().unwrap().to_string();
    assert!(warning.contains("total only in 2 of 3 files (1.csv, 2.csv)"));
    assert!(warning.contains("total_usd, channel only in 1 of 3 files (3.csv)"));

    // A view passes the warning on, other queries do not get it.
    let view = sandbox.query("SELECT sum(total) FROM all_sales").await;
    let view = view.unwrap();
    assert_eq!(view[1].lines().nth(1), Some("100.5"));
    assert_eq!(summary(&view)["warnings"][0], warning.as_str());
    let other = sandbox.query("SELECT 1 AS sales").await.unwrap();
    assert!(summary(&other).get("warnings").is_none());
    let table = sandbox.describe_table("sales", &[]).await.unwrap();
    assert_eq!(summary(&table)["warnings"][0], warning.as_str());
}

#[tokio::test]
async fn csv_files_with_reordered_columns_need_no_warning() {
    let files = [
        ("sales/1.csv", "total,total_usd\n1,2\n"),
        ("sales/2.csv", "total_usd,total\n20,10\n"),
    ];
    let (_dir, sandbox) = sandbox(&files, DRIFT).await;
    let reply = sandbox
        .query("SELECT sum(total), sum(total_usd) FROM sales")
        .await
        .unwrap();
    assert_eq!(reply[1].lines().nth(1), Some("11,22"));
    assert!(summary(&reply).get("warnings").is_none());
}

#[tokio::test]
async fn many_warnings_still_fit() {
    let mut files = Vec::new();
    let mut config = String::new();
    for table in 0..40 {
        for file in 0..12 {
            let column = format!("\"{} \"\"{table}\"\" {file}\"", "c".repeat(80));
            files.push((
                format!("t{table}/{file}.csv"),
                format!("id,{column}\n1,2\n"),
            ));
        }
        config += &format!("[[table]]\nname = \"t{table}\"\npath = \"t{table}\"\n");
    }
    let files: Vec<_> = files
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    let (_dir, sandbox) = sandbox(&files, &config).await;

    let list = sandbox.list_tables().await.unwrap();
    assert_eq!(list[1].lines().count(), 41);
    let union: Vec<_> = (0..40).map(|t| format!("SELECT id FROM t{t}")).collect();
    let query = sandbox.query(&union.join(" UNION ALL ")).await.unwrap();
    assert_eq!(summary(&query)["returned_rows"], MAX_ROWS);
    let table = sandbox.describe_table("t0", &[]).await.unwrap();
    for reply in [list, query, table] {
        assert!(chars(&reply) <= MAX_REPLY_CHARS);
        assert!(!summary(&reply)["warnings"][0].as_str().unwrap().is_empty());
    }
}

/// A sandbox without tables.
async fn limited(limits: &str) -> (TempDir, Sandbox) {
    sandbox(&[], &format!("[limits]\n{limits}\n")).await
}

/// The `code` and the whole error.
fn over_budget(reply: Result<Vec<String>>) -> (String, Value) {
    match reply {
        Err(e @ Error::OverBudget(_)) => {
            let error: Value = serde_json::from_str(&e.to_reply()).unwrap();
            assert!(error["stats"]["seconds"].is_number(), "{error}");
            assert!(error["error"]["hint"].is_string(), "{error}");
            (error["error"]["code"].as_str().unwrap().into(), error)
        }
        other => panic!("{other:?}"),
    }
}

const DISTINCT: &str = "SELECT count(DISTINCT value) FROM generate_series(1, 3000000)";

#[tokio::test]
async fn replies_say_what_the_query_used() {
    let (_dir, sandbox) = people().await;
    for reply in [
        sandbox.query("SELECT * FROM people").await.unwrap(),
        sandbox.describe_table("people", &[]).await.unwrap(),
        sandbox.list_tables().await.unwrap(),
    ] {
        let stats = &summary(&reply)["stats"];
        assert!(stats["seconds"].is_number(), "{stats}");
        assert!(stats["scanned_mb"].is_number(), "{stats}");
        assert!(stats["peak_memory_mb"].is_number(), "{stats}");
    }
    let reply = sandbox.query(DISTINCT).await.unwrap();
    assert!(summary(&reply)["stats"]["peak_memory_mb"].as_u64() > Some(10));
}

#[tokio::test]
async fn memory_is_limited() {
    // Cannot go on with temporary files.
    let (_dir, join) = limited("memory_mb = 8").await;
    let sql = "SELECT count(*) FROM generate_series(1, 3000000) a \
         JOIN generate_series(1, 3000000) b ON a.value = b.value";
    let (code, error) = over_budget(join.query(sql).await);
    assert_eq!(code, "BUDGET_MEMORY");
    let message = error["error"]["message"].as_str().unwrap();
    assert!(message.contains("more than 8 MB of memory"), "{message}");
    assert!(join.query("SELECT 1").await.is_ok());

    // Can, if there is room for them.
    let (_dir, spill) = limited("memory_mb = 64").await;
    let reply = spill.query(DISTINCT).await.unwrap();
    assert_eq!(reply[1].lines().nth(1), Some("3000000"));
    let (_dir, full) = limited("memory_mb = 24\ntemp_disk_mb = 1").await;
    let (code, error) = over_budget(full.query(DISTINCT).await);
    assert_eq!(code, "BUDGET_MEMORY");
    let message = error["error"]["message"].as_str().unwrap();
    assert!(message.contains("temporary disk space"), "{error}");
}

#[tokio::test]
async fn bytes_read_are_limited() {
    let line = format!("1,{}\n", "x".repeat(1_000));
    let big = format!("id,text\n{}", line.repeat(1_500));
    let files = [("small.csv", "id\n1\n"), ("big.csv", big.as_str())];
    let config = r#"
        [limits]
        scan_mb = 1
        [[table]]
        name = "small"
        path = "small.csv"
        [[table]]
        name = "big"
        path = "big.csv"
    "#;
    let (_dir, sandbox) = sandbox(&files, config).await;
    let (code, _) = over_budget(sandbox.query("SELECT count(*) FROM big").await);
    assert_eq!(code, "BUDGET_SCAN");
    // The count starts again for every query.
    for _ in 0..3 {
        assert!(sandbox.query("SELECT count(*) FROM small").await.is_ok());
    }
}

#[tokio::test]
async fn config_mistakes_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.csv"), "x\n1\n").unwrap();
    std::fs::write(dir.path().join("b.jsonl"), "{}\n").unwrap();
    std::fs::write(dir.path().join("c.txt"), "x\n").unwrap();
    for (config, expected) in [
        ("[[table]]\nname = \"a\"\npath = \"nope.csv\"", "nope.csv"),
        ("[[table]]\nname = \"a\"\npath = \"c.txt\"", "c.txt"),
        ("[[table]]\nname = \"a\"\npath = \".\"", "different types"),
        ("[[table]]\nname = \"a\"\npaht = \"a.csv\"", "paht"),
        (
            "[[table]]\nname = \"a\"\npath = \"a.csv\"\n[[view]]\nname = \"a\"\nsql = \"SELECT 1\"",
            "more than once",
        ),
        (
            "[[view]]\nname = \"v\"\nsql = \"SELECT * FROM nope\"",
            "view v",
        ),
        (
            "[[table]]\nname = \"a\"\npath = \"a.csv\"\nbinary_as_string = true",
            "Parquet only",
        ),
        ("[limits]\ntime_s = 0", "time_s"),
        ("[limits]\nmemory = 1", "memory"),
    ] {
        let path = write_config(dir.path(), config);
        let error = Sandbox::open(&path, dir.path())
            .await
            .err()
            .expect(config)
            .to_string();
        assert!(error.contains(expected), "{config}: {error}");
    }
}

/// 200,000 rows in 4 row groups, sorted by `id`.
async fn numbers(limits: &str) -> (TempDir, Sandbox) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("numbers.parquet");
    let write = format!(
        "COPY (SELECT value AS id, md5(CAST(value AS VARCHAR)) AS hash, value % 7 AS small \
         FROM generate_series(1, 200000)) TO '{}' STORED AS PARQUET \
         OPTIONS ('format.max_row_group_size' '50000')",
        path.display()
    );
    let ctx = datafusion::prelude::SessionContext::new();
    ctx.sql(&write).await.unwrap().collect().await.unwrap();
    let config = format!("{limits}\n[[table]]\nname = \"numbers\"\npath = \"numbers.parquet\"\n");
    let config = write_config(dir.path(), &config);
    let sandbox = Sandbox::open(&config, dir.path()).await.unwrap();
    (dir, sandbox)
}

async fn estimate(sandbox: &Sandbox, sql: &str) -> Value {
    summary(&sandbox.estimate(sql).await.unwrap())
}

fn mb(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

#[tokio::test]
async fn estimates_are_close_to_what_queries_read() {
    let (_dir, sandbox) = numbers("").await;
    let sql = "SELECT count(DISTINCT hash) FROM numbers";
    let estimated = estimate(&sandbox, sql).await;
    assert_eq!(estimated["files"], 1, "{estimated}");
    assert_eq!(estimated["row_groups"], 4, "{estimated}");
    assert_eq!(estimated["within_limit"], true, "{estimated}");
    let stats = summary(&sandbox.query(sql).await.unwrap())["stats"].clone();
    let (estimated_mb, read_mb) = (
        mb(&estimated["estimated_scan_mb"]),
        mb(&stats["scanned_mb"]),
    );
    assert!(read_mb > 1.0, "{stats}");
    assert!(
        (0.9..=1.1).contains(&(estimated_mb / read_mb)),
        "estimated {estimated_mb} MB, read {read_mb} MB"
    );

    // Fewer columns, and row groups that the statistics rule out.
    let all = mb(&estimate(&sandbox, "SELECT * FROM numbers").await["estimated_scan_mb"]);
    let one = mb(&estimate(&sandbox, "SELECT sum(small) FROM numbers").await["estimated_scan_mb"]);
    assert!(
        one < estimated_mb && estimated_mb < all,
        "{one} {estimated_mb} {all}"
    );
    let last = estimate(
        &sandbox,
        "SELECT count(hash) FROM numbers WHERE id > 150000",
    )
    .await;
    assert_eq!(last["row_groups"], 1, "{last}");
    assert_eq!(last["row_groups_skipped"], 3, "{last}");
    assert!(
        mb(&last["estimated_scan_mb"]) < estimated_mb / 3.0,
        "{last}"
    );

    let nothing = estimate(&sandbox, "SELECT 1").await;
    assert_eq!(nothing["files"], 0, "{nothing}");
    assert_eq!(nothing["estimated_scan_mb"], 0.0, "{nothing}");
}

#[tokio::test]
async fn estimates_say_whether_a_query_fits_the_limit() {
    let (_dir, sandbox) = numbers("[limits]\nscan_mb = 1").await;
    let over = estimate(&sandbox, "SELECT count(DISTINCT hash) FROM numbers").await;
    assert_eq!(over["within_limit"], false, "{over}");
    assert_eq!(over["scan_limit_mb"], 1, "{over}");
    assert!(
        over["hint"].as_str().unwrap().contains("Read less"),
        "{over}"
    );
    // Stops after 201 rows.
    let early = estimate(&sandbox, "SELECT hash FROM numbers").await;
    assert!(
        early["hint"]
            .as_str()
            .unwrap()
            .contains("may read much less"),
        "{early}"
    );
    let fits = estimate(&sandbox, "SELECT count(*) FROM numbers WHERE small = 3").await;
    assert_eq!(fits["within_limit"], true, "{fits}");
    // Nothing is run, and nothing that writes is planned.
    let (_, error) = codes(sandbox.estimate("DELETE FROM numbers").await);
    assert_eq!(error, "READ_ONLY");
}

#[tokio::test]
async fn pages_in_no_order_are_flagged() {
    let (_dir, sandbox) = numbers("").await;
    for (sql, flagged) in [
        ("SELECT id FROM numbers LIMIT 10 OFFSET 10", true),
        (
            "SELECT * FROM (SELECT id FROM numbers OFFSET 5) LIMIT 3",
            true,
        ),
        (
            "SELECT id FROM numbers ORDER BY id LIMIT 10 OFFSET 10",
            false,
        ),
        (
            "SELECT id AS i FROM numbers ORDER BY hash LIMIT 10 OFFSET 10",
            false,
        ),
        ("SELECT id FROM numbers LIMIT 10", false),
    ] {
        let warnings = summary(&sandbox.query(sql).await.unwrap())["warnings"].to_string();
        assert_eq!(
            warnings.contains("OFFSET without ORDER BY"),
            flagged,
            "{sql}"
        );
        let warnings = estimate(&sandbox, sql).await["warnings"].to_string();
        assert_eq!(
            warnings.contains("OFFSET without ORDER BY"),
            flagged,
            "{sql}"
        );
    }
}

/// The code, and the whole reply, of a call that failed.
fn codes(reply: Result<Vec<String>>) -> (Value, String) {
    let error = reply.expect_err("the call should fail").to_reply();
    let json: Value = serde_json::from_str(&error).unwrap();
    let code = json["error"]["code"].as_str().unwrap().to_string();
    assert!(json["error"]["message"].is_string(), "{json}");
    (json, code)
}

#[tokio::test]
async fn errors_have_a_code_and_say_what_to_do() {
    let (_dir, sandbox) = people().await;
    let cases = [
        ("SELEC 1", "SQL_SYNTAX", None),
        ("SELECT 'abc", "SQL_SYNTAX", None),
        ("SELECT 1; SELECT 2", "BAD_REQUEST", None),
        ("", "BAD_REQUEST", None),
        ("SELECT * FROM peple", "UNKNOWN_TABLE", Some("people")),
        ("SELECT * FROM 'people.csv'", "UNKNOWN_TABLE", None),
        (
            "SELECT full_name FROM people",
            "UNKNOWN_COLUMN",
            Some("\"Full Name\""),
        ),
        (
            "SELECT \"full name\" FROM people",
            "UNKNOWN_COLUMN",
            Some("\"Full Name\""),
        ),
        (
            "SELECT p.nte FROM people p",
            "UNKNOWN_COLUMN",
            Some("p.note"),
        ),
        (
            "SELECT id FROM people a JOIN people b ON a.id = b.id",
            "AMBIGUOUS_COLUMN",
            None,
        ),
        (
            "SELECT uper(note) FROM people",
            "UNKNOWN_FUNCTION",
            Some("upper"),
        ),
        (
            "SELECT date_diff('day', now(), now())",
            "UNKNOWN_FUNCTION",
            None,
        ),
        ("SELECT unix_timestamp(now())", "UNKNOWN_FUNCTION", None),
        ("SELECT sum(id > 1) FROM people", "BAD_ARGUMENTS", None),
        ("SELECT abs()", "BAD_ARGUMENTS", None),
        ("SELECT note - 'x' FROM people", "TYPE_MISMATCH", None),
        (
            "SELECT CAST(\"Full Name\" AS INT) FROM people",
            "TYPE_MISMATCH",
            None,
        ),
        ("SELECT id, count(*) FROM people", "PLAN_ERROR", None),
        ("SELECT 1 / 0", "EXECUTION_ERROR", None),
    ];
    for (sql, code, suggestion) in cases {
        let (json, found) = codes(sandbox.query(sql).await);
        assert_eq!(found, code, "{sql}: {json}");
        let suggestions = json["error"]["did_you_mean"].to_string();
        if let Some(name) = suggestion {
            assert_eq!(json["error"]["did_you_mean"][0], name, "{sql}: {json}");
        }
        // DataFusion's advice that agents cannot follow, and its wrong guesses.
        let text = json.to_string();
        assert!(
            !text.contains("enable_ident_normalization"),
            "{sql}: {json}"
        );
        assert!(!suggestions.contains("date_bin"), "{sql}: {json}");
    }

    let (json, code) = codes(sandbox.query("SELECT date_diff('day', now(), now())").await);
    assert!(
        json["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("date_part('epoch'"),
        "{code}"
    );
    let (json, code) = codes(sandbox.describe_table("peopel", &[]).await);
    assert_eq!(code, "UNKNOWN_TABLE");
    assert_eq!(json["error"]["did_you_mean"][0], "people", "{json}");
    let (json, code) = codes(
        sandbox
            .describe_table("people", &["Note".into(), "nope".into()])
            .await,
    );
    assert_eq!(code, "UNKNOWN_COLUMN");
    assert!(
        json["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("\"Full Name\""),
        "{json}"
    );
}
