//! Sits between Claude Code and the MCP server under test and measures it from
//! outside: size of every tool result as the server sent it (Claude Code
//! truncates large ones before they reach the transcript), RSS every 200 ms,
//! and whether the server died on its own. Bytes are passed through unchanged.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::signal::unix::{SignalKind, signal};

use crate::Result;

const RSS_INTERVAL: Duration = Duration::from_millis(200);
/// The server is stopped above this, and counts as killed by the OS. macOS
/// would rather swap until the whole machine is unusable.
pub const MEMORY_LIMIT_MB: f64 = 16.0 * 1024.0;
/// Messages up to this size are parsed to count characters exactly.
const PARSE_LIMIT: usize = 16 << 20;

#[derive(Clone)]
struct Log(Arc<Mutex<std::fs::File>>, Instant);

impl Log {
    fn write(&self, mut event: Value) {
        event["ms"] = json!(self.1.elapsed().as_millis() as u64);
        let mut file = self.0.lock().unwrap();
        let _ = writeln!(file, "{event}");
    }
}

pub async fn run(log: &Path, command: &[String]) -> Result<()> {
    let (program, args) = command.split_first().ok_or("proxy: no server command")?;
    let log = Log(
        // Claude Code may restart a server that died: keep the earlier events.
        Arc::new(Mutex::new(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)?,
        )),
        Instant::now(),
    );
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let pid = child.id().ok_or("proxy: server exited at once")?;
    log.write(json!({"event": "start", "pid": pid}));

    let mut server_in = child.stdin.take().unwrap();
    let server_out = child.stdout.take().unwrap();
    let closing = Arc::new(AtomicBool::new(false));

    let requests = tokio::spawn({
        let (log, closing) = (log.clone(), closing.clone());
        async move {
            let mut lines = BufReader::new(tokio::io::stdin());
            let mut line = Vec::new();
            while matches!(lines.read_until(b'\n', &mut line).await, Ok(n) if n > 0) {
                if let Ok(message) = serde_json::from_slice::<Value>(&line)
                    && message["method"] == "tools/call"
                {
                    log.write(json!({"event": "call", "id": message["id"], "tool": message["params"]["name"]}));
                }
                if server_in.write_all(&line).await.is_err() || server_in.flush().await.is_err() {
                    break;
                }
                line.clear();
            }
            closing.store(true, Ordering::SeqCst);
        }
    });
    let responses = tokio::spawn(forward_responses(server_out, log.clone()));
    let sampler = tokio::spawn(sample_rss(pid, log.clone()));

    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let status = tokio::select! {
        status = child.wait() => status?,
        _ = async {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
                _ = requests => {}
            }
        } => {
            closing.store(true, Ordering::SeqCst);
            // Claude Code is done with the server: give it a moment, then kill it.
            match tokio::time::timeout(Duration::from_millis(500), child.wait()).await {
                Ok(status) => status?,
                Err(_) => {
                    child.kill().await?;
                    child.wait().await?
                }
            }
        }
    };
    sampler.abort();
    log.write(json!({
        "event": "exit",
        "pid": pid,
        "status": status.to_string(),
        "crashed": !closing.load(Ordering::SeqCst),
    }));
    let _ = tokio::time::timeout(Duration::from_secs(1), responses).await;
    // Blocked stdin reads would keep the runtime alive.
    std::process::exit(0)
}

async fn forward_responses(mut server_out: tokio::process::ChildStdout, log: Log) {
    let mut stdout = tokio::io::stdout();
    let mut chunk = vec![0; 1 << 16];
    let mut line = Vec::new();
    // Characters are counted on the fly for messages too large to parse.
    let (mut bytes, mut chars) = (0usize, 0usize);
    while let Ok(n @ 1..) = server_out.read(&mut chunk).await {
        if stdout.write_all(&chunk[..n]).await.is_err() || stdout.flush().await.is_err() {
            return;
        }
        for part in chunk[..n].split_inclusive(|b| *b == b'\n') {
            bytes += part.len();
            chars += part.iter().filter(|b| (**b as i8) >= -0x40).count();
            if bytes <= PARSE_LIMIT {
                line.extend_from_slice(part);
            }
            if part.ends_with(b"\n") {
                log_response(&line, bytes, chars, &log);
                line.clear();
                (bytes, chars) = (0, 0);
            }
        }
    }
}

fn log_response(line: &[u8], bytes: usize, chars: usize, log: &Log) {
    if bytes > PARSE_LIMIT {
        log.write(json!({"event": "result", "id": null, "chars": chars, "exact": false}));
        return;
    }
    let Ok(message) = serde_json::from_slice::<Value>(line) else {
        return;
    };
    if let Some(content) = message["result"]["content"].as_array() {
        let chars: usize = content
            .iter()
            .filter_map(|c| c["text"].as_str())
            .map(|t| t.chars().count())
            .sum();
        log.write(json!({
            "event": "result", "id": message["id"], "chars": chars, "exact": true,
            "is_error": message["result"]["isError"] == true,
        }));
    }
}

async fn sample_rss(pid: u32, log: Log) {
    let mut peak = 0.0;
    let mut interval = tokio::time::interval(RSS_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        // RSS leaves out compressed and swapped pages, the footprint does not.
        // The server may have processes that do the work.
        let pids: Vec<u32> = [pid].into_iter().chain(children(pid).await).collect();
        let footprint: f64 = pids.iter().filter_map(|pid| footprint_mb(*pid)).sum();
        if footprint > MEMORY_LIMIT_MB {
            log.write(json!({"event": "memory_limit", "footprint_mb": footprint.round()}));
            // SAFETY: plain syscall. The pid is our child, not yet waited for.
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            return;
        }
        let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
        let kib = numbers_from("ps", &["-o", "rss=", "-p", &pids.join(",")]).await;
        let mib = kib.iter().sum::<f64>() / 1024.0;
        if mib > peak + 1.0 {
            peak = mib;
            log.write(json!({"event": "rss_peak", "mb": mib.round()}));
        }
    }
}

async fn children(pid: u32) -> Vec<u32> {
    let pids = numbers_from("pgrep", &["-P", &pid.to_string()]).await;
    pids.into_iter().map(|pid| pid as u32).collect()
}

/// One number per line of output. None on failure: the process may be gone.
async fn numbers_from(program: &str, args: &[&str]) -> Vec<f64> {
    let output = Command::new(program).args(args).output().await;
    let text = output.map_or_else(|_| Vec::new(), |o| o.stdout);
    let text = String::from_utf8_lossy(&text);
    text.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

#[cfg(target_os = "macos")]
fn footprint_mb(pid: u32) -> Option<f64> {
    // SAFETY: the buffer is the struct that this flavor fills in.
    let info = unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        let buffer = (&raw mut info).cast();
        (libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, buffer) == 0).then_some(info)
    }?;
    Some(info.ri_phys_footprint as f64 / (1 << 20) as f64)
}

#[cfg(not(target_os = "macos"))]
fn footprint_mb(_pid: u32) -> Option<f64> {
    None
}
