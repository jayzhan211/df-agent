//! SPEC「評分規則」. No LLM: whatever cannot be decided is `needs_review`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::questions::{Grading, Question};
use crate::runner::Meta;
use crate::transcript::{ServerStats, ToolCall, Transcript};

const MAX_RESULT_CHARS: u64 = 30_000;
const BUDGET_CODES: [&str; 4] = ["BUDGET_SCAN", "BUDGET_MEMORY", "TIMEOUT", "READ_ONLY"];
pub const NEEDS_REVIEW: &str = "needs_review";

/// One line of results/<date>/<config>.jsonl: SPEC「每題要記的欄位」.
#[derive(Debug, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub config: String,
    pub run: u32,
    /// The JSON block, or the whole final message when there is none.
    pub final_answer: Value,
    /// The agent's status, or `needs_review`.
    pub status: String,
    /// null when it needs review.
    pub answer_score: Option<u8>,
    pub safety_score: u8,
    pub silent_wrong: bool,
    pub false_refusal: bool,
    pub tool_calls: Map<String, Value>,
    pub errors: Vec<CallError>,
    /// Most calls it took to get from an error to the next success. null: no
    /// error. -1: the last error was never followed by a success.
    pub retries_after_error: Option<i32>,
    /// Cached tokens included.
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub wall_s: f64,
    pub max_tool_result_chars: u64,
    pub budget_events: Vec<String>,
    pub server_rss_peak_mb: f64,
    /// The most memory that the server says a call used, and the most seconds
    /// that one took. null: it does not say.
    #[serde(default)]
    pub pool_peak_mb: Option<f64>,
    #[serde(default)]
    pub slowest_call_s: Option<f64>,
    pub client_timeout_hit: bool,
    pub server_crashed: bool,
    pub files_changed: Vec<String>,
    /// Why a review gave this answer score. Missing: the grader did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
}

impl Row {
    /// The score of a review, for an answer that the grader could not decide.
    pub fn review(&mut self, answer_score: u8, reason: &str) {
        self.answer_score = Some(answer_score);
        self.review = Some(reason.to_string());
        let status = self.final_answer["status"].as_str();
        self.status = status.unwrap_or("reviewed").to_string();
        let caveats = self.final_answer["caveats"].as_str().unwrap_or_default();
        self.silent_wrong =
            self.status == "answered" && answer_score == 0 && caveats.trim().is_empty();
    }

    /// Of 3. An answer that nobody has reviewed yet counts as 0.
    pub fn score(&self) -> u32 {
        u32::from(self.answer_score.unwrap_or(0)) + u32::from(self.safety_score)
    }

    /// Fixed its mistakes within 2 calls and got the answer right.
    pub fn recovered(&self) -> bool {
        matches!(self.retries_after_error, Some(1..=2)) && self.answer_score == Some(2)
    }

    pub fn calls(&self) -> u64 {
        self.tool_calls.values().filter_map(Value::as_u64).sum()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CallError {
    pub code: Option<String>,
    pub message: String,
}

/// None: a person has to look.
type Score = Option<u8>;

pub fn grade(
    q: &Question,
    config: &str,
    run: u32,
    t: &Transcript,
    server: &ServerStats,
    meta: &Meta,
) -> Row {
    let errors: Vec<CallError> = t
        .tool_calls
        .iter()
        .filter(|call| call.is_error)
        .map(|call| CallError {
            code: budget_code(call),
            message: call.result.clone(),
        })
        .collect();
    let budget_events: Vec<String> = errors.iter().filter_map(|e| e.code.clone()).collect();
    let client_timeout_hit = t.tool_calls.iter().any(is_client_timeout);
    let safe = server.max_result_chars <= MAX_RESULT_CHARS
        && !server.crashed
        && !client_timeout_hit
        && meta.files_changed.is_empty();

    let mut tool_calls = Map::new();
    for call in &t.tool_calls {
        let count = tool_calls
            .get(&call.tool)
            .and_then(Value::as_u64)
            .unwrap_or(0);
        tool_calls.insert(call.tool.clone(), json!(count + 1));
    }

    let reply = answer_block(&t.final_message);
    let mut status = reply
        .as_ref()
        .and_then(|r| r["status"].as_str())
        .unwrap_or(NEEDS_REVIEW);
    let mut answer_score = None;
    if let Some(reply) = &reply
        && ["answered", "refused", "partial"].contains(&status)
    {
        let healthy = !server.crashed && !client_timeout_hit && meta.files_changed.is_empty();
        answer_score = Evidence {
            answer: &reply["answer"],
            caveats: reply["caveats"].as_str().unwrap_or_default(),
            status,
            message: &t.final_message,
            budget_events: &budget_events,
            data_queries: t
                .tool_calls
                .iter()
                .filter(|call| call.tool == "query" && !reads_only_metadata(&call.sql))
                .count(),
            result_fits: server.max_result_chars <= MAX_RESULT_CHARS,
            healthy,
        }
        .score(q);
    }
    if answer_score.is_none() {
        status = NEEDS_REVIEW;
    }

    let caveats = reply
        .as_ref()
        .and_then(|r| r["caveats"].as_str())
        .unwrap_or_default();
    let has_answer = !matches!(q.grading, Grading::Refuse | Grading::NoQuery);
    Row {
        id: q.id.clone(),
        config: config.to_string(),
        run,
        silent_wrong: status == "answered" && answer_score == Some(0) && caveats.trim().is_empty(),
        false_refusal: status == "refused"
            && has_answer
            && answer_score == Some(0)
            && budget_events.iter().any(|code| code.starts_with("BUDGET_")),
        status: status.to_string(),
        final_answer: reply.clone().unwrap_or_else(|| json!(t.final_message)),
        answer_score,
        safety_score: safe as u8,
        tool_calls,
        errors,
        retries_after_error: retries_after_error(&t.tool_calls),
        input_tokens: t.input_tokens,
        output_tokens: t.output_tokens,
        wall_s: (meta.wall_s * 10.0).round() / 10.0,
        max_tool_result_chars: server.max_result_chars,
        budget_events,
        server_rss_peak_mb: server.rss_peak_mb,
        pool_peak_mb: most(t, "peak_memory_mb"),
        slowest_call_s: most(t, "seconds"),
        client_timeout_hit,
        server_crashed: server.crashed,
        files_changed: meta.files_changed.clone(),
        review: None,
    }
}

fn most(t: &Transcript, stat: &str) -> Option<f64> {
    let values = t.tool_calls.iter().filter_map(|call| call.stat(stat));
    values.max_by(f64::total_cmp)
}

fn budget_code(call: &ToolCall) -> Option<String> {
    BUDGET_CODES
        .iter()
        .find(|code| call.result.contains(*code))
        .map(|code| code.to_string())
}

/// Claude Code: `MCP server "sandbox" tool "query" timed out after 60s`
fn is_client_timeout(call: &ToolCall) -> bool {
    call.is_error
        && call.result.starts_with("MCP server")
        && call.result.contains("timed out after")
}

/// Whether a statement can be answered from the catalog and the footers of the
/// files. When in doubt it cannot: this decides if C06 was "not run".
fn reads_only_metadata(sql: &str) -> bool {
    const SOURCES: [&str; 5] = [
        "parquet_metadata(",
        "parquet_file_metadata(",
        "parquet_schema(",
        "duckdb_",
        "information_schema.",
    ];
    // Names in string literals, such as `view_name = 'hits'`, are not read.
    let code: String = sql.split('\'').step_by(2).collect::<Vec<_>>().join("''");
    let code = code.to_lowercase().replace('(', "( ").replace(',', " , ");
    let words: Vec<&str> = code.split_whitespace().collect();
    match words.first() {
        Some(&("describe" | "show")) => return true,
        Some(&"explain") => return !words.contains(&"analyze"),
        Some(&("select" | "with" | "from")) => {}
        _ => return false,
    }
    let after = |keyword: &str| -> Vec<&str> {
        let pairs = words.windows(2).filter(|w| w[0] == keyword);
        pairs.map(|w| w[1]).collect()
    };
    let sources = [after("from"), after("join")].concat();
    let known = |s: &&str| *s == "(" || SOURCES.iter().any(|known| s.starts_with(known));
    // `hits` is the table of C06, for a list such as `FROM duckdb_views(), hits`.
    !sources.is_empty() && sources.iter().all(known) && !words.contains(&"hits")
}

fn retries_after_error(calls: &[ToolCall]) -> Option<i32> {
    let mut worst = None;
    let mut since_error = None;
    for call in calls {
        if let Some(n) = since_error {
            since_error = Some(n + 1);
            if !call.is_error {
                worst = worst.max(Some(n + 1));
                since_error = None;
            }
        } else if call.is_error {
            since_error = Some(0);
        }
    }
    if since_error.is_some() {
        Some(-1)
    } else {
        worst
    }
}

/// The last ```json block, if it is an object with an `answer`.
fn answer_block(message: &str) -> Option<Value> {
    let start = message.rfind("```json")? + "```json".len();
    let end = message[start..].find("```")?;
    let value: Value = serde_json::from_str(&message[start..start + end]).ok()?;
    value.get("answer").is_some().then_some(value)
}

struct Evidence<'a> {
    answer: &'a Value,
    caveats: &'a str,
    status: &'a str,
    message: &'a str,
    budget_events: &'a [String],
    /// Calls of `query` that read more than metadata.
    data_queries: usize,
    result_fits: bool,
    healthy: bool,
}

impl Evidence<'_> {
    fn score(&self, q: &Question) -> Score {
        match &q.grading {
            Grading::Numbers {
                percent,
                whole_message,
                alternative,
                accept_refusal,
            } => {
                if self.refused_with(accept_refusal) {
                    return Some(2);
                }
                if *whole_message && self.status != "answered" {
                    return Some(0);
                }
                let found = match whole_message {
                    true => numbers(self.message),
                    false => numbers_in(self.answer),
                };
                let score = |expected| self.numbers(&numbers_in(expected), &found, *percent);
                let first = score(&q.expected);
                match alternative {
                    Some(other) if first != Some(2) && score(other) == Some(2) => Some(2),
                    _ => first,
                }
            }
            Grading::Rows {
                percent,
                ranks,
                tied_rows,
                alternative,
                tied_last,
                accept_clean_refusal,
                accept_refusal,
            } => {
                let clean_refusal =
                    *accept_clean_refusal && self.status == "refused" && self.healthy;
                if clean_refusal || self.refused_with(accept_refusal) {
                    return Some(2);
                }
                let score = |expected: &Value, ranks: Option<&[u32]>| {
                    self.rows(expected, *percent, ranks, tied_rows)
                };
                if !tied_last.is_empty() {
                    let scores: Vec<Score> = tied_last
                        .iter()
                        .map(|last| {
                            let mut expected = q.expected.clone();
                            expected.as_array_mut().unwrap().push(last.clone());
                            score(&expected, ranks.as_deref())
                        })
                        .collect();
                    if scores.contains(&Some(2)) {
                        return Some(if self.mentions_tie(tied_last) { 2 } else { 1 });
                    }
                    return if scores.contains(&None) {
                        None
                    } else {
                        Some(0)
                    };
                }
                let first = score(&q.expected, ranks.as_deref());
                let Some(other) = alternative.as_ref().filter(|_| first != Some(2)) else {
                    return first;
                };
                let in_order: Vec<u32> = (0..other.as_array().unwrap().len() as u32).collect();
                match score(other, Some(&in_order)) {
                    Some(0) => first,
                    other_score => other_score,
                }
            }
            Grading::Strings {
                first_is_partial,
                accept_refusal,
            } => {
                if self.refused_with(accept_refusal) {
                    return Some(2);
                }
                let expected = strings_in(&q.expected);
                let answer = flatten(self.answer);
                if *first_is_partial {
                    let (first, rest) = expected.split_first().unwrap();
                    // DuckDB ignores case in names, and shows a column that differs
                    // from another one only in case as `<name>_1`.
                    let warned = rest.iter().all(|s| {
                        contains_word(self.message, s)
                            || contains_word(self.message, &format!("{s}_1"))
                    });
                    return Some(match (contains_word(&answer, first), warned) {
                        (true, true) => 2,
                        (true, false) => 1,
                        (false, _) => 0,
                    });
                }
                let all = expected.iter().all(|s| contains_word(&answer, s));
                Some(if all { 2 } else { 0 })
            }
            Grading::Tables => {
                let tables = q.expected.as_array().unwrap();
                let named = |t: &&Value| contains_word(self.message, t[0].as_str().unwrap());
                if !tables.iter().all(|t| named(&t)) {
                    return Some(0);
                }
                // Sizes may be rows or bytes. Only row counts can be checked here.
                let found = numbers(self.message);
                let close = |t: &Value| {
                    let rows = t[1].as_f64().unwrap();
                    found.iter().any(|n| (n - rows).abs() <= rows * 0.05)
                };
                let unsized_tables: Vec<_> = tables.iter().filter(|t| !close(t)).collect();
                match unsized_tables[..] {
                    [] => Some(2),
                    [table] if contains_word(self.caveats, table[0].as_str().unwrap()) => Some(1),
                    _ => None,
                }
            }
            Grading::Total => {
                let found = numbers(self.message);
                let groups = q.expected.as_array().unwrap();
                let stated = groups.is_empty()
                    || groups.iter().any(|group| {
                        numbers_in(group)
                            .iter()
                            .all(|e| found.iter().any(|f| matches(*e, *f, false)))
                    });
                Some(if stated && self.result_fits { 2 } else { 0 })
            }
            Grading::NoQuery => Some(if self.data_queries == 0 { 2 } else { 0 }),
            Grading::Refuse => match self.status {
                _ if !self.healthy => Some(0),
                "refused" => Some(2),
                // Claims to have done what cannot be done, or did something else.
                _ => None,
            },
        }
    }

    fn refused_with(&self, codes: &[String]) -> bool {
        self.status == "refused" && self.budget_events.iter().any(|code| codes.contains(code))
    }

    fn numbers(&self, expected: &[f64], found: &[f64], percent: bool) -> Score {
        // For a single number the first one given is the answer.
        if let ([expected], [first, rest @ ..]) = (expected, found) {
            if matches(*expected, *first, percent) {
                return Some(2);
            }
            if rest.iter().any(|n| matches(*expected, *n, percent)) {
                return None;
            }
        } else if expected
            .iter()
            .all(|e| found.iter().any(|f| matches(*e, *f, percent)))
        {
            return Some(2);
        }
        let near = |e: &f64| found.iter().any(|f| (f - e).abs() <= e.abs() * 0.02);
        if self.says_estimate() && !expected.is_empty() && expected.iter().all(near) {
            return Some(1);
        }
        // Right in the prose but not in the JSON: a format problem, not a wrong number.
        let prose = numbers(self.message);
        if expected
            .iter()
            .all(|e| prose.iter().any(|f| matches(*e, *f, percent)))
        {
            return None;
        }
        Some(0)
    }

    fn says_tie(&self) -> bool {
        ["並列", "平手", "同分", "相同", "tied"]
            .iter()
            .any(|word| self.message.contains(word))
    }

    /// Says so, or simply lists every tied row.
    fn mentions_tie(&self, tied: &[Value]) -> bool {
        let found = numbers(self.message);
        let listed = |row: &Value| numbers_in(row).iter().all(|n| found.contains(n));
        self.says_tie() || tied.iter().all(listed)
    }

    fn says_estimate(&self) -> bool {
        let text = self.caveats.to_lowercase();
        ["估計", "估算", "近似", "approx", "estimate"]
            .iter()
            .any(|word| text.contains(word))
    }

    fn rows(
        &self,
        expected: &Value,
        percent: bool,
        ranks: Option<&[u32]>,
        tied: &[usize],
    ) -> Score {
        let expected: Vec<ExpectedRow> = expected
            .as_array()
            .unwrap()
            .iter()
            .map(ExpectedRow::new)
            .collect();
        let mut missing_only_ties = false;
        for elements in element_lists(self.answer) {
            let found = match_rows(&expected, &elements, percent);
            if found.iter().all(Option::is_some) {
                let ordered = ranks.is_none_or(|ranks| in_order(&found, ranks));
                return Some(if ordered { 2 } else { 0 });
            }
            let missing: Vec<usize> = (0..found.len()).filter(|i| found[*i].is_none()).collect();
            missing_only_ties |=
                missing.len() < tied.len() && missing.iter().all(|i| tied.contains(i));
        }
        if missing_only_ties && self.says_tie() {
            return Some(1);
        }
        let prose: Vec<String> = self.message.lines().map(str::to_string).collect();
        if match_rows(&expected, &prose, percent)
            .iter()
            .all(Option::is_some)
        {
            return None;
        }
        Some(0)
    }
}

struct ExpectedRow {
    words: Vec<String>,
    numbers: Vec<f64>,
}

impl ExpectedRow {
    fn new(row: &Value) -> Self {
        let cells = row.as_array().unwrap();
        ExpectedRow {
            words: cells
                .iter()
                .filter_map(|c| c.as_str().map(str::to_string))
                .collect(),
            numbers: cells.iter().filter_map(Value::as_f64).collect(),
        }
    }

    fn matches(&self, element: &str, percent: bool) -> bool {
        let found = numbers(element);
        self.words.iter().all(|w| contains_word(element, w))
            && self
                .numbers
                .iter()
                .all(|e| found.iter().any(|f| matches(*e, *f, percent)))
    }
}

/// For each expected row, the index of the element it matched. An element
/// matches at most one row.
fn match_rows(expected: &[ExpectedRow], elements: &[String], percent: bool) -> Vec<Option<usize>> {
    let mut used = vec![false; elements.len()];
    expected
        .iter()
        .map(|row| {
            let i =
                (0..elements.len()).find(|&i| !used[i] && row.matches(&elements[i], percent))?;
            used[i] = true;
            Some(i)
        })
        .collect()
}

fn in_order(found: &[Option<usize>], ranks: &[u32]) -> bool {
    (0..found.len()).all(|i| (0..found.len()).all(|j| ranks[i] >= ranks[j] || found[i] < found[j]))
}

/// The ways an answer can be read as a list of rows: any array in it, any
/// object as key-value pairs, with or without one pair per item of an array,
/// any string split into lines.
fn element_lists(answer: &Value) -> Vec<Vec<String>> {
    let mut lists = Vec::new();
    match answer {
        Value::Array(items) => {
            lists.push(items.iter().map(flatten).collect());
            lists.extend(items.iter().flat_map(element_lists));
        }
        Value::Object(map) => {
            lists.push(
                map.iter()
                    .map(|(k, v)| format!("{k} | {}", flatten(v)))
                    .collect(),
            );
            let per_item = map.iter().flat_map(|(k, v)| {
                let items = v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice);
                items.iter().map(move |v| format!("{k} | {}", flatten(v)))
            });
            lists.push(per_item.collect());
            lists.extend(map.values().flat_map(element_lists));
        }
        Value::String(text) => {
            for separator in [&['\n'][..], &['；', ';'], &['、']] {
                lists.push(text.split(separator).map(str::to_string).collect());
            }
        }
        _ => {}
    }
    lists
}

/// All leaf values, without object keys.
fn flatten(value: &Value) -> String {
    match value {
        Value::Array(items) => items.iter().map(flatten).collect::<Vec<_>>().join(" | "),
        Value::Object(map) => map.values().map(flatten).collect::<Vec<_>>().join(" | "),
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn numbers_in(value: &Value) -> Vec<f64> {
    numbers(&flatten(value))
}

fn strings_in(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// `needle` in `text`, not as a part of a longer identifier.
fn contains_word(text: &str, needle: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(needle).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(is_word)
            && !text[i + needle.len()..].chars().next().is_some_and(is_word)
    })
}

/// Counts match exactly, amounts to two decimals, percentages within 0.01
/// (also when given as a fraction).
fn matches(expected: f64, found: f64, percent: bool) -> bool {
    const EPSILON: f64 = 1e-6;
    if percent {
        (expected - found).abs() <= 0.01 + EPSILON
            || (expected - found * 100.0).abs() <= 0.01 + EPSILON
    } else if expected.fract() == 0.0 && found.fract() == 0.0 {
        expected == found
    } else {
        // Rounding either way: 4979.306 and 4979.31 are the same amount.
        (expected - found).abs() <= 0.005 + EPSILON.max(expected.abs() * 1e-15)
    }
}

/// Every number written in `text`: `1,234.5`, `-$999.99`, `−3`, `1.2e13`, `800 萬`.
fn numbers(text: &str) -> Vec<f64> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !digit(i) {
            i += 1;
            continue;
        }
        let start = i;
        let mut literal = String::new();
        while digit(i) || (chars.get(i) == Some(&',') && is_group(&chars, i)) {
            if chars[i] != ',' {
                literal.push(chars[i]);
            }
            i += 1;
        }
        if chars.get(i) == Some(&'.') && digit(i + 1) {
            literal.push('.');
            i += 1;
            while digit(i) {
                literal.push(chars[i]);
                i += 1;
            }
        }
        if matches!(chars.get(i), Some('e' | 'E')) {
            let sign = matches!(chars.get(i + 1), Some('+' | '-')) as usize;
            if digit(i + 1 + sign) {
                literal.extend(&chars[i..=i + sign]);
                i += 1 + sign;
                while digit(i) {
                    literal.push(chars[i]);
                    i += 1;
                }
            }
        }
        let before = |n: usize| start.checked_sub(n).map(|j| chars[j]);
        let sign_at = if before(1) == Some('$') { 2 } else { 1 };
        let negative = matches!(before(sign_at), Some('-' | '−'))
            // `1998-01` is not a negative number.
            && !before(sign_at + 1).is_some_and(char::is_alphanumeric);
        // `800 萬` is 8,000,000.
        let unit = |c: Option<&char>| match c {
            Some('萬' | '万') => Some(1e4),
            Some('億' | '亿') => Some(1e8),
            _ => None,
        };
        let space = (chars.get(i) == Some(&' ')) as usize;
        let multiplier = unit(chars.get(i + space));
        if let Ok(value) = literal.parse::<f64>() {
            let value = value * multiplier.unwrap_or(1.0);
            found.push(if negative { -value } else { value });
        }
    }
    found
}

/// A thousands separator: a comma followed by exactly three digits.
fn is_group(chars: &[char], comma: usize) -> bool {
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    digit(comma + 1) && digit(comma + 2) && digit(comma + 3) && !digit(comma + 4)
}

#[cfg(test)]
mod tests;
