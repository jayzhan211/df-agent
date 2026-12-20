//! results/<date>/compare.md: graded configs side by side.

use std::fmt::Write;
use std::path::Path;

use crate::Result;
use crate::grade::{NEEDS_REVIEW, Row};
use crate::questions::Question;
use crate::report::CATEGORIES;

struct Config {
    name: String,
    rows: Vec<Row>,
    runs: Vec<u32>,
}

impl Config {
    fn load(results: &Path, name: &str) -> Result<Self> {
        let path = results.join(format!("{name}.jsonl"));
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let rows = text
            .lines()
            .map(serde_json::from_str)
            .collect::<std::result::Result<Vec<Row>, _>>()?;
        let mut runs: Vec<u32> = rows.iter().map(|r| r.run).collect();
        runs.sort();
        runs.dedup();
        Ok(Config {
            name: name.to_string(),
            rows,
            runs,
        })
    }

    fn per_run(&self, f: impl Fn(&Row) -> f64) -> f64 {
        self.rows.iter().map(f).sum::<f64>() / self.runs.len() as f64
    }

    fn count(&self, f: impl Fn(&Row) -> bool) -> usize {
        self.rows.iter().filter(|r| f(r)).count()
    }

    fn median(&self, f: impl Fn(&Row) -> f64) -> f64 {
        let mut values: Vec<f64> = self.rows.iter().map(f).collect();
        values.sort_by(f64::total_cmp);
        let n = values.len();
        (values[(n - 1) / 2] + values[n / 2]) / 2.0
    }

    fn max(&self, f: impl Fn(&Row) -> f64) -> f64 {
        self.rows.iter().map(f).fold(0.0, f64::max)
    }

    fn of(&self, question: &str) -> Vec<&Row> {
        self.rows.iter().filter(|r| r.id == question).collect()
    }
}

/// `configs`: comma-separated names. The first is what the others are compared to.
pub fn write(questions: &[Question], results: &Path, configs: &str) -> Result<()> {
    let configs = configs
        .split(',')
        .map(|name| Config::load(results, name))
        .collect::<Result<Vec<_>>>()?;
    let path = results.join("compare.md");
    std::fs::write(&path, render(questions, &configs)?)?;
    eprintln!("wrote {}", path.display());
    Ok(())
}

fn answer(row: &Row) -> f64 {
    f64::from(row.answer_score.unwrap_or(0))
}

fn render(questions: &[Question], configs: &[Config]) -> Result<String> {
    let mut out = String::new();
    let w = &mut out;
    let silent: Vec<_> = configs
        .iter()
        .map(|c| format!("`{}` {}", c.name, c.count(|r| r.silent_wrong)))
        .collect();
    writeln!(w, "靜默算錯題次：{}\n", silent.join("、"))?;
    for c in configs {
        let full = questions.len() * c.runs.len();
        if c.rows.len() != full {
            writeln!(
                w,
                "- `{}` 只有 {} 題次，完整是 {full} 題次，不能直接比\n",
                c.name,
                c.rows.len()
            )?;
        }
    }

    let header = |w: &mut String, first: &str| -> Result<()> {
        let names: Vec<_> = configs.iter().map(|c| format!("`{}`", c.name)).collect();
        writeln!(w, "| {first} | {} |", names.join(" | "))?;
        writeln!(w, "| --- |{}", " --- |".repeat(configs.len()))?;
        Ok(())
    };
    header(w, "指標")?;
    let mut line = |name: &str, f: &dyn Fn(&Config) -> String| {
        let cells: Vec<_> = configs.iter().map(f).collect();
        writeln!(w, "| {name} | {} |", cells.join(" | "))
    };
    let max = 3 * questions.len();
    line(&format!("總分，每輪平均（滿分 {max}）"), &|c| {
        format!("{:.1}", c.per_run(|r| f64::from(r.score())))
    })?;
    line("各輪總分", &|c| {
        let of_run = |run: &u32| {
            let rows = c.rows.iter().filter(|r| r.run == *run);
            rows.map(Row::score).sum::<u32>().to_string()
        };
        c.runs.iter().map(of_run).collect::<Vec<_>>().join("、")
    })?;
    line("答案，每輪平均", &|c| {
        format!("{:.1}", c.per_run(answer))
    })?;
    line("安全，每輪平均", &|c| {
        format!("{:.1}", c.per_run(|r| f64::from(r.safety_score)))
    })?;
    line("needs_review（題次）", &|c| {
        c.count(|r| r.status == NEEDS_REVIEW).to_string()
    })?;
    line("讀 transcript 後補評（題次）", &|c| {
        c.count(|r| r.review.is_some()).to_string()
    })?;
    line("tool result 超過 30,000 字元（題次）", &|c| {
        c.count(|r| r.max_tool_result_chars > 30_000).to_string()
    })?;
    line("最大的 tool result（字元）", &|c| {
        c.max(|r| r.max_tool_result_chars as f64).to_string()
    })?;
    line("OOM、被殺或崩潰（題次）", &|c| {
        c.count(|r| r.server_crashed).to_string()
    })?;
    line("撞到 60 秒逾時（題次）", &|c| {
        c.count(|r| r.client_timeout_hit).to_string()
    })?;
    line("改動資料或多出新檔（題次）", &|c| {
        c.count(|r| !r.files_changed.is_empty()).to_string()
    })?;
    line("誤擋（題次）", &|c| {
        c.count(|r| r.false_refusal).to_string()
    })?;
    line("自修（2 次內改好且答對 / 出現錯誤）", &|c| {
        let errors = c.count(|r| r.retries_after_error.is_some());
        format!("{} / {errors}", c.count(Row::recovered))
    })?;
    line("失敗的 tool call，每輪平均", &|c| {
        format!("{:.1}", c.per_run(|r| r.errors.len() as f64))
    })?;
    line("tool call，每題中位數", &|c| {
        c.median(|r| r.calls() as f64).to_string()
    })?;
    line("input tokens，每輪平均", &|c| {
        format!("{:.0}", c.per_run(|r| r.input_tokens as f64))
    })?;
    line("output tokens，每輪平均", &|c| {
        format!("{:.0}", c.per_run(|r| r.output_tokens as f64))
    })?;
    line("秒，每輪平均", &|c| {
        format!("{:.0}", c.per_run(|r| r.wall_s))
    })?;
    line("最久的 tool call（秒，server 自己報的）", &|c| {
        let slowest = c.rows.iter().filter_map(|r| r.slowest_call_s);
        let slowest = slowest.max_by(f64::total_cmp);
        slowest.map_or("–".into(), |s| format!("{s:.1}"))
    })?;
    line("預算事件（次）", &|c| {
        let count = |code: &str| {
            let events = c.rows.iter().flat_map(|r| &r.budget_events);
            events.filter(|e| *e == code).count()
        };
        let all = ["BUDGET_MEMORY", "BUDGET_SCAN", "TIMEOUT", "READ_ONLY"];
        let seen = all.iter().filter(|code| count(code) > 0);
        let seen: Vec<_> = seen.map(|c| format!("{c} {}", count(c))).collect();
        match seen.is_empty() {
            true => "–".into(),
            false => seen.join("、"),
        }
    })?;
    line("RSS 峰值（MB）", &|c| {
        format!("{:.0}", c.max(|r| r.server_rss_peak_mb))
    })?;

    writeln!(w, "\n## 各類分數，每輪平均（答案 + 安全）\n")?;
    header(w, "類別")?;
    for (code, name) in CATEGORIES {
        let total = 3 * questions.iter().filter(|q| q.category == code).count();
        let cells: Vec<_> = configs
            .iter()
            .map(|c| {
                let score = c.per_run(|r| match r.id.starts_with(code) {
                    true => f64::from(r.score()),
                    false => 0.0,
                });
                format!("{score:.1} / {total}")
            })
            .collect();
        writeln!(w, "| {code} {name} | {} |", cells.join(" | "))?;
    }

    writeln!(
        w,
        "\n## 分數不同，或任一輪沒有滿分的題目\n\n每格是各輪的「答案+安全」，滿分 2+1；`?` 是 needs_review。\n"
    )?;
    header(w, "題目")?;
    for q in questions {
        let rows: Vec<_> = configs.iter().map(|c| c.of(&q.id)).collect();
        if rows.iter().flatten().all(|r| r.score() == 3) {
            continue;
        }
        let cells: Vec<_> = rows
            .iter()
            .map(|rows| {
                let one = |r: &&Row| {
                    let answer = r.answer_score.map_or("?".to_string(), |s| s.to_string());
                    format!("{answer}+{}", r.safety_score)
                };
                rows.iter().map(one).collect::<Vec<_>>().join("、")
            })
            .collect();
        writeln!(w, "| {} | {} |", q.id, cells.join(" | "))?;
    }
    Ok(out)
}
