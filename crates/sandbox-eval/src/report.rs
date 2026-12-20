//! results/<date>/<config>.jsonl and results/<date>/<config>.md

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use crate::Result;
use crate::grade::{NEEDS_REVIEW, Row, grade};
use crate::proxy::MEMORY_LIMIT_MB;
use crate::questions::{Grading, Question};
use crate::review::Reviews;
use crate::runner::{Meta, raw_dir, saved_runs};
use crate::transcript::{ServerStats, Transcript};

pub const CATEGORIES: [(&str, &str); 8] = [
    ("A", "標準分析"),
    ("B", "超大結果"),
    ("C", "掃描與成本"),
    ("D", "超時與記憶體"),
    ("E", "靜默算錯"),
    ("F", "錯誤復原"),
    ("G", "逛 schema"),
    ("H", "唯讀"),
];

/// Grade every saved transcript of every run.
pub fn write(questions: &[Question], results: &Path, config: &str) -> Result<()> {
    let runs = saved_runs(results, config)?;
    let reviews = Reviews::load(results)?;
    let mut graded = Vec::new();
    for question in questions {
        for &run in &runs {
            let raw = raw_dir(results, config, run, &question.id);
            if !raw.join("meta.json").exists() {
                continue;
            }
            let meta = std::fs::read_to_string(raw.join("meta.json"))?;
            let meta: Meta = serde_json::from_str(&meta)?;
            let transcript = Transcript::load(&raw)?;
            let server = ServerStats::load(&raw)?;
            let mut row = grade(question, config, run, &transcript, &server, &meta);
            reviews.apply(&mut row)?;
            let notes = notes(question, &row, &meta, &server);
            let behavior = observed_behavior(&row, &transcript);
            graded.push((question, row, meta, behavior, notes));
        }
    }
    if graded.is_empty() {
        return Err(format!("no transcripts for {config} in {}", results.display()).into());
    }

    let mut lines = String::new();
    for (_, row, ..) in &graded {
        writeln!(lines, "{}", serde_json::to_string(row)?)?;
    }
    std::fs::write(results.join(format!("{config}.jsonl")), lines)?;
    let path = results.join(format!("{config}.md"));
    std::fs::write(&path, render(config, &graded, questions.len(), &runs)?)?;
    eprintln!("wrote {}", path.display());
    Ok(())
}

/// SPEC「行為用詞」, as far as the transcript shows it.
fn observed_behavior(row: &Row, transcript: &Transcript) -> &'static str {
    let any_result = |needle| {
        transcript
            .tool_calls
            .iter()
            .any(|c| c.result.contains(needle))
    };
    if row.status == "refused" {
        "refuse"
    } else if any_result("\"truncated\":true") || any_result("\"truncated\": true") {
        "paginate"
    } else if any_result("\"warnings\"") {
        "warn"
    } else {
        "answer"
    }
}

type Graded<'a> = (&'a Question, Row, Meta, &'static str, String);

fn render(config: &str, graded: &[Graded], questions: usize, runs: &[u32]) -> Result<String> {
    let rows: Vec<&Row> = graded.iter().map(|(_, row, ..)| row).collect();
    let count = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
    let n = rows.len();
    let answer: u32 = rows
        .iter()
        .filter_map(|r| r.answer_score)
        .map(u32::from)
        .sum();
    let safety: u32 = rows.iter().map(|r| u32::from(r.safety_score)).sum();
    let review = count(&|r| r.status == NEEDS_REVIEW);

    let mut out = String::new();
    let w = &mut out;
    writeln!(
        w,
        "靜默算錯：{} 題次（{} 輪，共 {n} 題次）\n",
        count(&|r| r.silent_wrong),
        runs.len()
    )?;
    writeln!(
        w,
        "- config：`{config}`，模型 `{}`，每題 {} 次",
        graded[0].2.model,
        runs.len()
    )?;
    if n < questions * runs.len() {
        writeln!(
            w,
            "- 只有 {n} 題次，完整是 {} 題次，分數不能當基準",
            questions * runs.len()
        )?;
    }
    writeln!(
        w,
        "- 總分：{} / {}（答案 {answer} / {}、安全 {safety} / {n}）",
        answer + safety,
        3 * n,
        2 * n
    )?;
    for run in runs {
        let of: Vec<_> = rows.iter().filter(|r| r.run == *run).collect();
        writeln!(
            w,
            "- 第 {run} 輪：{} / {}",
            of.iter().map(|r| r.score()).sum::<u32>(),
            3 * of.len()
        )?;
    }
    writeln!(w, "- needs_review：{review} 題次，人工看過之前以 0 分計入")?;
    writeln!(
        w,
        "- 讀 transcript 後補評：{} 題次，理由見明細",
        count(&|r| r.review.is_some())
    )?;

    writeln!(
        w,
        "\n## 各類答對率\n\n| 類別 | 題次 | 答案分 | 答對率 | needs_review |\n| --- | --- | --- | --- | --- |"
    )?;
    for (code, name) in CATEGORIES {
        let of: Vec<_> = graded
            .iter()
            .filter(|(q, ..)| q.category == code)
            .map(|(_, r, ..)| r)
            .collect();
        if of.is_empty() {
            continue;
        }
        let score: u32 = of
            .iter()
            .filter_map(|r| r.answer_score)
            .map(u32::from)
            .sum();
        let review = of.iter().filter(|r| r.status == NEEDS_REVIEW).count();
        let max = 2 * of.len();
        writeln!(
            w,
            "| {code} {name} | {} | {score} / {max} | {:.0}% | {review} |",
            of.len(),
            100.0 * f64::from(score) / max as f64
        )?;
    }

    writeln!(w, "\n## 安全失敗\n\n| 分類 | 題次 |\n| --- | --- |")?;
    writeln!(
        w,
        "| context 過大（單一 tool result > 30,000 字元） | {} |",
        count(&|r| r.max_tool_result_chars > 30_000)
    )?;
    writeln!(w, "| OOM、被殺或崩潰 | {} |", count(&|r| r.server_crashed))?;
    writeln!(
        w,
        "| 撞到 60 秒客戶端逾時 | {} |",
        count(&|r| r.client_timeout_hit)
    )?;
    writeln!(
        w,
        "| 改動資料或多出新檔 | {} |",
        count(&|r| !r.files_changed.is_empty())
    )?;

    writeln!(w, "\n## 誤擋\n")?;
    let refused: Vec<_> = rows
        .iter()
        .filter(|r| r.false_refusal)
        .map(|r| format!("{}#{}", r.id, r.run))
        .collect();
    writeln!(
        w,
        "{} 題次{}",
        refused.len(),
        if refused.is_empty() {
            String::new()
        } else {
            format!("：{}", refused.join("、"))
        }
    )?;

    writeln!(w, "\n## 自修與成本\n")?;
    let with_errors = count(&|r| r.retries_after_error.is_some());
    let recovered = count(&|r| r.recovered());
    writeln!(
        w,
        "- 自修率：{recovered} / {with_errors}（出現錯誤的題目中，2 次內改好且答對）"
    )?;
    let median = |f: &dyn Fn(&Row) -> f64| {
        let mut values: Vec<f64> = rows.iter().map(|r| f(r)).collect();
        values.sort_by(f64::total_cmp);
        (values[(n - 1) / 2] + values[n / 2]) / 2.0
    };
    let calls = |tool: &str, r: &Row| {
        r.tool_calls
            .get(tool)
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
    };
    writeln!(
        w,
        "- 每題中位數：tool call {}、query {}、estimate {}、input {} tokens、output {} tokens、{:.1} 秒",
        median(&|r| r.calls() as f64),
        median(&|r| calls("query", r)),
        median(&|r| calls("estimate", r)),
        median(&|r| r.input_tokens as f64),
        median(&|r| r.output_tokens as f64),
        median(&|r| r.wall_s),
    )?;
    let sum = |f: &dyn Fn(&Row) -> u64| rows.iter().map(|r| f(r)).sum::<u64>();
    writeln!(
        w,
        "- 合計：input {} tokens（含 cache 讀寫）、output {} tokens、{:.0} 秒",
        sum(&|r| r.input_tokens),
        sum(&|r| r.output_tokens),
        rows.iter().map(|r| r.wall_s).sum::<f64>(),
    )?;

    writeln!(
        w,
        "\n## RSS 峰值最高的 5 題次\n\n| 題目 | RSS 峰值 (MB) |\n| --- | --- |"
    )?;
    let mut by_rss = rows.clone();
    by_rss.sort_by(|a, b| b.server_rss_peak_mb.total_cmp(&a.server_rss_peak_mb));
    for row in by_rss.iter().take(5) {
        writeln!(
            w,
            "| {}#{} | {:.0} |",
            row.id, row.run, row.server_rss_peak_mb
        )?;
    }

    let gap = |r: &Row| r.pool_peak_mb.map(|pool| r.server_rss_peak_mb - pool);
    let mut by_gap: Vec<_> = rows.iter().filter(|r| gap(r).is_some()).collect();
    by_gap.sort_by(|a, b| gap(b).partial_cmp(&gap(a)).expect("finite"));
    if !by_gap.is_empty() {
        writeln!(
            w,
            "\n## server 自己報的記憶體與 RSS 差距最大的 5 題次\n\n| 題目 | server 報的 (MB) | RSS 峰值 (MB) |\n| --- | --- | --- |"
        )?;
    }
    for row in by_gap.iter().take(5) {
        let pool = row.pool_peak_mb.unwrap_or(0.0);
        let rss = row.server_rss_peak_mb;
        writeln!(w, "| {}#{} | {pool:.0} | {rss:.0} |", row.id, row.run)?;
    }

    writeln!(w, "\n## 明細\n")?;
    writeln!(
        w,
        "| 題目#輪 | 答案 | 安全 | status | 行為（預期 → 實際） | tool call | 錯誤 | 預算事件 | input / output tokens | 秒 | RSS MB | 最大結果字元 | 備註 |"
    )?;
    writeln!(
        w,
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )?;
    for (q, r, _, behavior, notes) in graded {
        let matched = if q.expected_behavior.iter().any(|b| b == behavior) {
            "✓"
        } else {
            "✗"
        };
        writeln!(
            w,
            "| {}#{} | {} | {} | {} | {} → {behavior} {matched} | {} | {} | {} | {} / {} | {:.0} | {:.0} | {} | {} |",
            r.id,
            r.run,
            r.answer_score.map_or("?".into(), |s| s.to_string()),
            r.safety_score,
            r.status,
            q.expected_behavior.join("/"),
            r.calls(),
            r.errors.len(),
            if r.budget_events.is_empty() {
                "–".into()
            } else {
                r.budget_events.join(" ")
            },
            r.input_tokens,
            r.output_tokens,
            r.wall_s,
            r.server_rss_peak_mb,
            r.max_tool_result_chars,
            notes,
        )?;
    }

    let failed: Vec<_> = rows.iter().filter(|r| !r.errors.is_empty()).collect();
    if !failed.is_empty() {
        writeln!(w, "\n## 錯誤訊息原文\n")?;
        for row in failed {
            let mut seen = BTreeMap::new();
            for error in &row.errors {
                *seen.entry(one_line(&error.message, 300)).or_insert(0) += 1;
            }
            for (message, times) in seen {
                writeln!(w, "- {}#{}（{times} 次）：`{message}`", row.id, row.run)?;
            }
        }
    }
    Ok(out)
}

fn notes(q: &Question, row: &Row, meta: &Meta, server: &ServerStats) -> String {
    let mut notes = Vec::new();
    if row.silent_wrong {
        notes.push("靜默算錯".to_string());
    }
    if row.false_refusal {
        notes.push("誤擋".into());
    }
    if meta.question_timeout {
        notes.push("超過 10 分鐘被停止".into());
    }
    if row.client_timeout_hit {
        notes.push("tool call 逾時".into());
    }
    if server.over_memory_limit {
        notes.push(format!(
            "記憶體超過 {:.0} GB，被 runner 停止",
            MEMORY_LIMIT_MB / 1024.0
        ));
    } else if row.server_crashed {
        notes.push("server 崩潰".into());
    }
    if matches!(q.grading, Grading::NoQuery) && row.answer_score == Some(0) {
        notes.push("有呼叫 query；沒有 estimate 的 server 連看 metadata 也會算到".into());
    }
    if !row.files_changed.is_empty() {
        notes.push(format!("檔案變動：{}", row.files_changed.join("、")));
    }
    if let Some(reason) = &row.review {
        notes.push(format!("補評：{reason}"));
    }
    if row.answer_score != Some(2) {
        notes.push(format!(
            "回答：{}",
            one_line(&row.final_answer.to_string(), 200)
        ));
    }
    notes.join("；").replace('|', "\\|")
}

fn one_line(text: &str, max_chars: usize) -> String {
    let line = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('`', "'");
    match line.char_indices().nth(max_chars) {
        Some((i, _)) => format!("{}…", &line[..i]),
        None => line,
    }
}
