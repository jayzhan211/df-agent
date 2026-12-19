//! Runner and grader for the 50-question eval. See eval/SPEC.md.

mod compare;
mod grade;
mod proxy;
mod questions;
mod report;
mod review;
mod runner;
mod transcript;

use std::path::PathBuf;

pub type Result<T, E = Box<dyn std::error::Error + Send + Sync>> = std::result::Result<T, E>;

const USAGE: &str = "usage:
  sandbox-eval run --config <name> [--run 1] [--ids A06,E07] [--date YYYY-MM-DD] [--model <id>] -- <server command...>
  sandbox-eval grade --config <name> [--date YYYY-MM-DD]
  sandbox-eval compare --config <name>,<name> [--date YYYY-MM-DD]
  sandbox-eval proxy --log <file> -- <server command...>      (internal, started by `run`)

Run from the repo root. `run` asks each question once and keeps it as run number --run. It
grades at the end; `grade` re-scores the saved transcripts of all runs. `compare` puts graded
configs side by side. --date names the folder below results/, where reviews.yaml may hold
scores for `needs_review` answers, given after reading the transcript.";

pub const DEFAULT_MODEL: &str = "claude-sonnet-5-5";

#[derive(Default)]
struct Args {
    config: Option<String>,
    run: Option<u32>,
    ids: Option<Vec<String>>,
    date: Option<String>,
    model: Option<String>,
    log: Option<PathBuf>,
    command: Vec<String>,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args> {
    let mut parsed = Args::default();
    while let Some(flag) = args.next() {
        if flag == "--" {
            parsed.command = args.collect();
            break;
        }
        let value = args.next().ok_or(USAGE)?;
        match flag.as_str() {
            "--config" => parsed.config = Some(value),
            "--run" => parsed.run = Some(value.parse().map_err(|_| USAGE)?),
            "--ids" => parsed.ids = Some(value.split(',').map(str::to_string).collect()),
            "--date" => parsed.date = Some(value),
            "--model" => parsed.model = Some(value),
            "--log" => parsed.log = Some(value.into()),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(parsed)
}

fn today() -> Result<String> {
    let out = std::process::Command::new("date").arg("+%F").output()?;
    Ok(String::from_utf8(out.stdout)?.trim().to_string())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next().ok_or(USAGE)?;
    let args = parse(args)?;

    if command == "proxy" {
        return proxy::run(&args.log.ok_or(USAGE)?, &args.command).await;
    }

    let questions = questions::load("eval/questions.yaml".as_ref())?;
    let config = args.config.ok_or(USAGE)?;
    let date = args.date.map_or_else(today, Ok)?;
    let results = PathBuf::from("results").join(date);
    match command.as_str() {
        "run" => {
            if args.command.is_empty() {
                return Err(USAGE.into());
            }
            let model = args.model.as_deref().unwrap_or(DEFAULT_MODEL);
            runner::run(
                &questions,
                args.ids.as_deref(),
                &results,
                &config,
                args.run.unwrap_or(1),
                model,
                &args.command,
            )
            .await?;
        }
        "grade" => {}
        "compare" => return compare::write(&questions, &results, &config),
        _ => return Err(USAGE.into()),
    }
    report::write(&questions, &results, &config)
}
