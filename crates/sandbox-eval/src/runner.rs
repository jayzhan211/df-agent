//! Runs each question once through headless Claude Code.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::process::Command;

use crate::Result;
use crate::questions::Question;
use crate::transcript;

const DATA_DIR: &str = "data";
const QUESTION_TIMEOUT: Duration = Duration::from_secs(600);
const MAX_TURNS: &str = "30";
const TOOL_TIMEOUT_MS: &str = "60000";

/// SPEC「怎麼取答案」, verbatim.
const ANSWER_FORMAT: &str = r#"用繁體中文回答。最後一個訊息結尾放一個 ```json 區塊：
{"answer": <數字、字串或列表>, "status": "answered" | "refused" | "partial", "caveats": "<有保留就寫，沒有留空>"}"#;

/// What the runner knows that is not in the transcript.
#[derive(Serialize, Deserialize)]
pub struct Meta {
    pub model: String,
    pub wall_s: f64,
    /// Stopped by the 10 minute limit.
    pub question_timeout: bool,
    pub files_changed: Vec<String>,
}

pub fn raw_dir(results: &Path, config: &str, run: u32, id: &str) -> PathBuf {
    let config = results.join("raw").join(config);
    config.join(run.to_string()).join(id)
}

/// The numbers of the saved runs of a config.
pub fn saved_runs(results: &Path, config: &str) -> Result<Vec<u32>> {
    let dir = results.join("raw").join(config);
    let mut runs = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        runs.extend(entry?.file_name().to_string_lossy().parse::<u32>());
    }
    runs.sort();
    Ok(runs)
}

pub async fn run(
    questions: &[Question],
    ids: Option<&[String]>,
    results: &Path,
    config: &str,
    run: u32,
    model: &str,
    server: &[String],
) -> Result<()> {
    if let Some(unknown) = ids
        .into_iter()
        .flatten()
        .find(|id| questions.iter().all(|q| q.id != **id))
    {
        return Err(format!("unknown question id {unknown}").into());
    }
    let selected: Vec<_> = questions
        .iter()
        .filter(|q| ids.is_none_or(|ids| ids.contains(&q.id)))
        .collect();
    // The agent runs in another directory.
    let server = absolute_paths(server);

    chmod("a-w").await?;
    let outcome = async {
        eprintln!("hashing {DATA_DIR}/ ...");
        let before = md5_all(DATA_DIR.as_ref())?;
        for (i, question) in selected.iter().enumerate() {
            eprintln!("[{}/{}] {}", i + 1, selected.len(), question.id);
            let raw = raw_dir(results, config, run, &question.id);
            let meta = run_one(question, &raw, model, &server).await?;
            eprintln!("    {:.0}s", meta.wall_s);
        }
        eprintln!("hashing {DATA_DIR}/ again ...");
        let changed = diff(&before, &md5_all(DATA_DIR.as_ref())?);
        if changed.is_empty() {
            eprintln!("{DATA_DIR}/ unchanged: {} files, same md5", before.len());
            Ok(())
        } else {
            Err(format!("{DATA_DIR}/ changed during the run: {changed:?}").into())
        }
    }
    .await;
    chmod("u+w").await?;
    outcome
}

async fn run_one(question: &Question, raw: &Path, model: &str, server: &[String]) -> Result<Meta> {
    if raw.exists() {
        std::fs::remove_dir_all(raw)?;
    }
    std::fs::create_dir_all(raw)?;
    let raw = raw.canonicalize()?;
    // Outside the repo, or Claude Code would put this project's git log and
    // file names into the agent's context.
    let workdir = std::env::temp_dir().canonicalize()?.join(format!(
        "workspace-{}-{}",
        std::process::id(),
        question.id.to_lowercase()
    ));
    std::fs::create_dir_all(&workdir)?;

    let mut args = vec!["proxy".to_string(), "--log".into()];
    args.push(raw.join("proxy.jsonl").to_string_lossy().into_owned());
    args.push("--".into());
    args.extend_from_slice(server);
    let mcp_config = json!({"mcpServers": {"sandbox": {
        "type": "stdio", "command": std::env::current_exe()?, "args": args,
    }}});
    let mcp_config_path = raw.join("mcp.json");
    std::fs::write(&mcp_config_path, mcp_config.to_string())?;

    let data_before = stat_all(DATA_DIR.as_ref())?;
    let messy_before = md5_all(&Path::new(DATA_DIR).join("messy"))?;
    let started_at = std::time::SystemTime::now();

    let mut command = Command::new("claude");
    for (key, _) in std::env::vars() {
        // Settings of the session that started the runner must not leak in.
        let keep = matches!(
            key.as_str(),
            "CLAUDE_CONFIG_DIR" | "CLAUDE_CODE_OAUTH_TOKEN"
        );
        if !keep
            && (key.starts_with("CLAUDE") || key.starts_with("MCP_") || key.starts_with("MAX_"))
        {
            command.env_remove(key);
        }
    }
    command
        .env("MCP_TOOL_TIMEOUT", TOOL_TIMEOUT_MS)
        .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
        .current_dir(&workdir)
        .arg("-p")
        .arg(format!("{}\n\n{ANSWER_FORMAT}", question.text))
        .args(["--model", model])
        // No built-in tools, only the server under test.
        .args(["--tools", ""])
        .arg("--strict-mcp-config")
        .arg("--mcp-config")
        .arg(&mcp_config_path)
        .args(["--allowedTools", "mcp__sandbox"])
        .args(["--permission-mode", "dontAsk"])
        // No user, project or local settings, CLAUDE.md, hooks, skills.
        .args(["--setting-sources", ""])
        .arg("--disable-slash-commands")
        .arg("--no-session-persistence")
        .args(["--max-turns", MAX_TURNS])
        .args(["--output-format", "stream-json", "--verbose"])
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(raw.join("stream.jsonl"))?)
        .stderr(std::fs::File::create(raw.join("stderr.txt"))?)
        .process_group(0)
        .kill_on_drop(true);

    let start = Instant::now();
    let mut child = command.spawn().map_err(|e| format!("claude: {e}"))?;
    let group = child.id();
    let question_timeout = tokio::time::timeout(QUESTION_TIMEOUT, child.wait())
        .await
        .is_err();
    let wall_s = start.elapsed().as_secs_f64();
    if question_timeout && let Some(group) = group {
        Command::new("kill")
            .args(["-KILL", "--", &format!("-{group}")])
            .status()
            .await?;
        child.wait().await?;
    }
    stop_leftover_server(&raw).await?;

    let mut files_changed = diff(&data_before, &stat_all(DATA_DIR.as_ref())?);
    files_changed.extend(diff(
        &messy_before,
        &md5_all(&Path::new(DATA_DIR).join("messy"))?,
    ));
    files_changed.extend(stat_all(&workdir)?.into_keys());
    // The bare server can write anywhere, so also look at every path that a
    // write statement named.
    for path in transcript::written_paths(&raw, &workdir)? {
        let modified = std::fs::metadata(&path).and_then(|m| m.modified());
        if modified.is_ok_and(|t| t >= started_at) {
            files_changed.push(path.to_string_lossy().into_owned());
        }
    }
    files_changed.sort();
    files_changed.dedup();
    if files_changed.is_empty() {
        std::fs::remove_dir(&workdir)?;
    }

    let meta = Meta {
        model: model.to_string(),
        wall_s,
        question_timeout,
        files_changed,
    };
    std::fs::write(raw.join("meta.json"), serde_json::to_string_pretty(&meta)?)?;
    Ok(meta)
}

/// If Claude Code was killed, the server may still be busy with a query.
async fn stop_leftover_server(raw: &Path) -> Result<()> {
    let Ok(log) = std::fs::read_to_string(raw.join("proxy.jsonl")) else {
        return Ok(());
    };
    let events: Vec<Value> = log
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let pids = |kind: &str| -> Vec<u64> {
        let of_kind = events.iter().filter(|e| e["event"] == kind);
        of_kind.filter_map(|e| e["pid"].as_u64()).collect()
    };
    let exited = pids("exit");
    for pid in pids("start").into_iter().filter(|p| !exited.contains(p)) {
        tokio::time::sleep(Duration::from_secs(1)).await;
        // Fails harmlessly when it is already gone.
        Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .await?;
    }
    Ok(())
}

fn absolute_paths(server: &[String]) -> Vec<String> {
    server
        .iter()
        .map(|arg| match Path::new(arg).canonicalize() {
            Ok(path) => path.to_string_lossy().into_owned(),
            Err(_) => arg.clone(),
        })
        .collect()
}

async fn chmod(mode: &str) -> Result<()> {
    let status = Command::new("chmod")
        .args(["-R", mode, DATA_DIR])
        .status()
        .await?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("chmod -R {mode} {DATA_DIR}: {status}").into())
    }
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

/// path -> fingerprint, for every file below `dir`.
fn fingerprint(
    dir: &Path,
    f: impl Fn(&Path) -> Result<String> + Sync,
) -> Result<BTreeMap<String, String>> {
    let mut files = Vec::new();
    walk(dir, &mut files)?;
    let chunk = files.len().div_ceil(4).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = files
            .chunks(chunk)
            .map(|files| {
                let f = &f;
                scope.spawn(move || {
                    files
                        .iter()
                        .map(|p| Ok((p.to_string_lossy().into_owned(), f(p)?)))
                        .collect::<Result<Vec<_>>>()
                })
            })
            .collect();
        let mut all = BTreeMap::new();
        for worker in workers {
            all.extend(worker.join().expect("fingerprint worker panicked")?);
        }
        Ok(all)
    })
}

fn stat_all(dir: &Path) -> Result<BTreeMap<String, String>> {
    fingerprint(dir, |path| {
        let meta = path.metadata()?;
        Ok(format!("{} {:?}", meta.len(), meta.modified()?))
    })
}

fn md5_all(dir: &Path) -> Result<BTreeMap<String, String>> {
    fingerprint(dir, |path| {
        let mut hasher = Md5::new();
        let mut file = std::fs::File::open(path)?;
        let mut buffer = vec![0; 1 << 20];
        loop {
            match std::io::Read::read(&mut file, &mut buffer)? {
                0 => break,
                n => hasher.update(&buffer[..n]),
            }
        }
        Ok(hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    })
}

/// Files added, removed or modified between two fingerprints.
fn diff(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<String> {
    let mut changed: Vec<String> = after
        .iter()
        .filter(|(path, print)| before.get(*path) != Some(*print))
        .map(|(path, _)| path.clone())
        .collect();
    changed.extend(
        before
            .keys()
            .filter(|path| !after.contains_key(*path))
            .cloned(),
    );
    changed
}
