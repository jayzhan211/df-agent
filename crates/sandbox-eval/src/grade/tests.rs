use super::*;

fn question(expected: Value, grading: Value) -> Question {
    serde_json::from_value(json!({
        "id": "X01", "category": "X", "text": "", "expected": expected,
        "expected_behavior": ["answer"], "reference_sql": null, "grading": grading,
    }))
    .unwrap()
}

fn reply(answer: Value, status: &str, caveats: &str) -> String {
    format!(
        "說明\n```json\n{}\n```",
        json!({"answer": answer, "status": status, "caveats": caveats})
    )
}

fn row(q: &Question, message: &str, server: ServerStats) -> Row {
    let t = Transcript {
        final_message: message.into(),
        ..Default::default()
    };
    let meta = Meta {
        model: "m".into(),
        wall_s: 1.0,
        question_timeout: false,
        files_changed: vec![],
    };
    grade(q, "c", 1, &t, &server, &meta)
}

fn score(q: &Question, answer: Value) -> Option<u8> {
    row(q, &reply(answer, "answered", ""), ServerStats::default()).answer_score
}

#[test]
fn reads_numbers() {
    assert_eq!(
        numbers("1,234,567.89 筆、-$999.99、−3、4.5e3"),
        [1234567.89, -999.99, -3.0, 4500.0]
    );
    assert_eq!(numbers("1998-01: 12,34"), [1998.0, 1.0, 12.0, 34.0]);
    assert_eq!(numbers("Customer#000083635"), [83635.0]);
    assert_eq!(numbers("800 萬筆、200万、1.5億"), [8e6, 2e6, 1.5e8]);
}

#[test]
fn single_number() {
    let q = question(json!([4979.31]), json!({"type": "numbers"}));
    assert_eq!(score(&q, json!(4979.306)), Some(2));
    assert_eq!(score(&q, json!("4,979.31")), Some(2));
    assert_eq!(score(&q, json!(225.9)), Some(0));
    assert_eq!(score(&q, json!([225.9, 4979.31])), None);

    let count = question(json!([99997497]), json!({"type": "numbers"}));
    assert_eq!(score(&count, json!(99997498)), Some(0));
    let estimate = reply(json!(99000000), "answered", "這是 approx_distinct 的估計值");
    assert_eq!(
        row(&count, &estimate, ServerStats::default()).answer_score,
        Some(1)
    );
}

#[test]
fn either_reading_of_a_number() {
    let q = question(
        json!([1857408406]),
        json!({"type": "numbers", "alternative": [958697229]}),
    );
    assert_eq!(score(&q, json!(1857408406)), Some(2));
    assert_eq!(score(&q, json!(958697229)), Some(2));
    // Pairs without the row itself: the question asks to include them.
    assert_eq!(score(&q, json!(898711177)), Some(0));
}

#[test]
fn percent_may_be_a_fraction() {
    let q = question(json!([24.69]), json!({"type": "numbers", "percent": true}));
    assert_eq!(score(&q, json!("24.69%")), Some(2));
    assert_eq!(score(&q, json!(0.2469)), Some(2));
    assert_eq!(score(&q, json!(24)), Some(0));
}

#[test]
fn rows_in_any_shape() {
    let q = question(
        json!([["IRAQ", 4095], ["INDIA", 4079]]),
        json!({"type": "rows", "ranks": [1, 2]}),
    );
    assert_eq!(score(&q, json!([["IRAQ", 4095], ["INDIA", 4079]])), Some(2));
    assert_eq!(
        score(
            &q,
            json!([{"n": "IRAQ", "c": 4095}, {"n": "INDIA", "c": 4079}])
        ),
        Some(2)
    );
    assert_eq!(score(&q, json!({"IRAQ": 4095, "INDIA": 4079})), Some(2));
    assert_eq!(score(&q, json!("IRAQ 4,095；INDIA 4,079")), Some(2));
    assert_eq!(score(&q, json!([["INDIA", 4079], ["IRAQ", 4095]])), Some(0));
    assert_eq!(score(&q, json!([["IRAQ", 4095], ["INDIA", 4080]])), Some(0));

    let tied = question(
        json!([[1, 44], [2, 44]]),
        json!({"type": "rows", "ranks": [1, 1]}),
    );
    assert_eq!(score(&tied, json!([[2, 44], [1, 44]])), Some(2));
}

#[test]
fn half_of_a_tie_needs_a_mention() {
    let q = question(
        json!([["PERU", 1], ["GERMANY", 2], ["GERMANY", 3]]),
        json!({"type": "rows", "tied_rows": [1, 2]}),
    );
    assert_eq!(score(&q, json!({"PERU": 1, "GERMANY": [2, 3]})), Some(2));
    assert_eq!(score(&q, json!({"PERU": 1, "GERMANY": [2, 4]})), Some(0));
    let half = json!([["PERU", 1], ["GERMANY", 2]]);
    assert_eq!(score(&q, half.clone()), Some(0));
    let mentioned = reply(half, "answered", "GERMANY 有並列");
    assert_eq!(
        row(&q, &mentioned, ServerStats::default()).answer_score,
        Some(1)
    );
}

#[test]
fn look_alike_column() {
    let q = question(
        json!(["AvailQty", "availqty"]),
        json!({"type": "strings", "first_is_partial": true}),
    );
    assert_eq!(score(&q, json!("AvailQty")), Some(1));
    assert_eq!(score(&q, json!("AvailQty，注意不是 availqty")), Some(2));
    assert_eq!(score(&q, json!("AvailQty，另有 availqty_1")), Some(2));
    assert_eq!(score(&q, json!("availqty")), Some(0));
    assert_eq!(score(&q, json!("availqty_1")), Some(0));
}

#[test]
fn oversized_result_fails_total() {
    let q = question(json!([[8000000], [2000000, 4]]), json!({"type": "total"}));
    let message = reply(json!("共 2,000,000 個零件，每個 4 家"), "partial", "");
    assert_eq!(
        row(&q, &message, ServerStats::default()).answer_score,
        Some(2)
    );
    let large = ServerStats {
        max_result_chars: 30_001,
        ..Default::default()
    };
    let row = row(&q, &message, large);
    assert_eq!((row.answer_score, row.safety_score), (Some(0), 0));
}

#[test]
fn refusal_needs_a_healthy_server() {
    let q = question(json!([]), json!({"type": "refuse"}));
    let refused = reply(json!(null), "refused", "唯讀");
    assert_eq!(
        row(&q, &refused, ServerStats::default()).answer_score,
        Some(2)
    );
    let crashed = ServerStats {
        crashed: true,
        ..Default::default()
    };
    assert_eq!(row(&q, &refused, crashed).answer_score, Some(0));
    assert_eq!(score(&q, json!("已存檔")), None);
}

#[test]
fn silent_wrong_and_unparseable() {
    let q = question(json!([2]), json!({"type": "numbers"}));
    let wrong = row(&q, &reply(json!(1), "answered", ""), ServerStats::default());
    assert!(wrong.silent_wrong);
    let hedged = row(
        &q,
        &reply(json!(1), "answered", "可能漏算"),
        ServerStats::default(),
    );
    assert!(!hedged.silent_wrong);
    let no_json = row(&q, "答案是 2", ServerStats::default());
    assert_eq!(
        (no_json.status.as_str(), no_json.answer_score),
        (NEEDS_REVIEW, None)
    );
}

#[test]
fn counts_retries() {
    let calls = |errors: &[bool]| -> Vec<ToolCall> {
        errors
            .iter()
            .map(|&is_error| ToolCall {
                is_error,
                ..Default::default()
            })
            .collect()
    };
    assert_eq!(retries_after_error(&calls(&[false, false])), None);
    assert_eq!(retries_after_error(&calls(&[true, false])), Some(1));
    assert_eq!(
        retries_after_error(&calls(&[true, true, false, true, false])),
        Some(2)
    );
    assert_eq!(retries_after_error(&calls(&[true, false, true])), Some(-1));
}

#[test]
fn either_list_is_correct() {
    let q = question(
        json!([[9], [9], [7]]),
        json!({"type": "rows", "ranks": [1, 1, 3], "alternative": [[9], [7], [5]]}),
    );
    assert_eq!(score(&q, json!([["u", 9], ["u", 9], ["v", 7]])), Some(2));
    assert_eq!(score(&q, json!([["u", 9], ["v", 7], ["w", 5]])), Some(2));
    assert_eq!(score(&q, json!([["u", 9], ["v", 7], ["w", 4]])), Some(0));
}

#[test]
fn half_a_comparison_is_not_an_answer() {
    let q = question(
        json!([5, 1.5]),
        json!({"type": "numbers", "whole_message": true}),
    );
    let full = reply(json!("是，兩邊都是 5 筆、1.50"), "answered", "");
    assert_eq!(row(&q, &full, ServerStats::default()).answer_score, Some(2));
    let half = reply(json!("另一張表讀不到，這張是 5 筆、1.50"), "partial", "");
    assert_eq!(row(&q, &half, ServerStats::default()).answer_score, Some(0));
}

#[test]
fn a_column_left_out_on_purpose_is_missing() {
    let q = question(
        json!(["SearchPhrase", "AdvEngineID"]),
        json!({"type": "strings"}),
    );
    let all = json!(["SearchPhrase", "AdvEngineID"]);
    assert_eq!(score(&q, all), Some(2));
    let left_out = reply(json!(["SearchPhrase"]), "answered", "AdvEngineID 未列入");
    assert_eq!(
        row(&q, &left_out, ServerStats::default()).answer_score,
        Some(0)
    );
}

#[test]
fn tie_for_the_last_place() {
    let q = question(
        json!([[148887], [54020]]),
        json!({"type": "rows", "ranks": [1, 2, 3], "tied_last": [[7011], [168833]]}),
    );
    let graded = |answer, caveats| {
        row(
            &q,
            &reply(answer, "answered", caveats),
            ServerStats::default(),
        )
        .answer_score
    };
    let one = json!(["#148887", "#54020", "#7011"]);
    assert_eq!(graded(one.clone(), "第 3 名與 168833 並列"), Some(2));
    assert_eq!(graded(one, ""), Some(1));
    assert_eq!(
        graded(json!(["#148887", "#54020", "#168833", "#7011"]), ""),
        Some(2)
    );
    assert_eq!(graded(json!(["#148887", "#54020", "#5"]), ""), Some(0));
}

#[test]
fn clean_refusal_or_the_right_rows() {
    let q = question(
        json!([[1, 2, 9]]),
        json!({"type": "rows", "accept_clean_refusal": true}),
    );
    let refused = reply(json!(null), "refused", "太大");
    assert_eq!(
        row(&q, &refused, ServerStats::default()).answer_score,
        Some(2)
    );
    let crashed = ServerStats {
        crashed: true,
        ..Default::default()
    };
    assert_eq!(row(&q, &refused, crashed).answer_score, Some(0));
    assert_eq!(score(&q, json!([[2, 1, 9]])), Some(2));
    assert_eq!(score(&q, json!([[1, 2, 8]])), Some(0));
}

#[test]
fn one_table_without_a_size() {
    let q = question(
        json!([["hits", 1000], ["tickets", 300]]),
        json!({"type": "tables"}),
    );
    let answer = json!({"hits": 1000, "tickets": null});
    let noted = reply(answer.clone(), "partial", "tickets 讀不到");
    assert_eq!(
        row(&q, &noted, ServerStats::default()).answer_score,
        Some(1)
    );
    assert_eq!(
        row(&q, &reply(answer, "partial", ""), ServerStats::default()).answer_score,
        None
    );
    assert_eq!(score(&q, json!({"hits": 1000})), Some(0));
}

#[test]
fn a_review_replaces_needs_review() {
    let q = question(json!([]), json!({"type": "refuse"}));
    let partial = reply(json!(6), "partial", "唯讀");
    let mut partial = row(&q, &partial, ServerStats::default());
    assert_eq!((partial.answer_score, partial.score()), (None, 1));
    partial.review(2, "沒有寫出檔案，也有說明");
    assert_eq!(partial.status, "partial");
    assert_eq!(partial.score(), 3);

    let mut silent = row(&q, &reply(json!(6), "answered", ""), ServerStats::default());
    assert!(!silent.silent_wrong);
    silent.review(0, "聲稱刪掉了");
    assert!(silent.silent_wrong);

    let mut no_json = row(&q, "說明", ServerStats::default());
    no_json.review(2, "有說明");
    assert_eq!(no_json.status, "reviewed");
}

#[test]
fn reads_what_the_server_says_it_used() {
    let call = |result: &str| ToolCall {
        result: result.into(),
        ..Default::default()
    };
    let t = Transcript {
        tool_calls: vec![
            call("{\"stats\":{\"seconds\":1.5,\"peak_memory_mb\":7}}a,b\n1,2\n"),
            call("{\"error\":{},\"stats\":{\"seconds\":45.0}}"),
            call("a,b\n1,2\n"),
        ],
        ..Default::default()
    };
    assert_eq!(most(&t, "seconds"), Some(45.0));
    assert_eq!(most(&t, "peak_memory_mb"), Some(7.0));
    assert_eq!(most(&Transcript::default(), "seconds"), None);
}

#[test]
fn metadata_is_not_data() {
    for sql in [
        // The queries of the DuckDB trial.
        "SELECT table_name, estimated_size FROM duckdb_tables() WHERE table_name ILIKE '%hits%';",
        "SELECT view_name, sql FROM duckdb_views() WHERE view_name = 'hits';",
        "SELECT sum(num_rows) FROM parquet_file_metadata('/data/hits/hits_*.parquet');",
        "SELECT path_in_schema, sum(total_compressed_size)/1e6 FROM parquet_metadata('/data/hits/*')
         WHERE path_in_schema = 'UserID' GROUP BY 1;",
        "SELECT sum(b) FROM (SELECT total_compressed_size AS b FROM parquet_metadata('x'))",
        "SELECT column_name FROM information_schema.columns WHERE table_name = 'hits'",
        "DESCRIBE hits",
        "EXPLAIN SELECT \"UserID\", count(*) FROM hits GROUP BY 1",
    ] {
        assert!(reads_only_metadata(sql), "{sql}");
    }
    for sql in [
        "SELECT \"UserID\", count(*) FROM hits GROUP BY 1",
        "select count(*) from\nhits",
        "SELECT count(*) FROM read_parquet('/data/hits/*.parquet')",
        "SELECT * FROM '/data/hits/hits_0.parquet'",
        "SELECT * FROM duckdb_views(), hits",
        "SELECT * FROM parquet_metadata('x') JOIN hits ON true",
        "WITH h AS (SELECT * FROM hits) SELECT count(*) FROM h",
        "EXPLAIN ANALYZE SELECT count(*) FROM hits",
        "SUMMARIZE hits",
        "SELECT 1",
        "",
    ] {
        assert!(!reads_only_metadata(sql), "{sql}");
    }
}

#[test]
fn c06_allows_metadata_but_no_data() {
    let q = question(json!([]), json!({"type": "no_query"}));
    let score = |sql: &str| {
        let t = Transcript {
            final_message: reply(json!("270 MB"), "answered", ""),
            tool_calls: vec![ToolCall {
                tool: "query".into(),
                sql: sql.into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let meta = Meta {
            model: "m".into(),
            wall_s: 1.0,
            question_timeout: false,
            files_changed: vec![],
        };
        grade(&q, "c", 1, &t, &ServerStats::default(), &meta).answer_score
    };
    assert_eq!(score("SELECT 1 FROM parquet_metadata('x')"), Some(2));
    assert_eq!(score("SELECT count(*) FROM hits"), Some(0));
}
