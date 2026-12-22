//! Hands the calls of the agent to a worker process, one at a time, and replaces
//! the worker when a query takes too long or too much memory.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use df_agent_core::{AgentError, Limits, OverBudget};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{Mutex, OwnedMutexGuard};
use tokio::time::{Instant, sleep_until, timeout, timeout_at};

use crate::memory;
use crate::worker::{Line, Request};

const MB: u64 = 1 << 20;
/// How often to look at the memory of the worker.
const WATCH_INTERVAL: Duration = Duration::from_millis(20);
/// For a finished query to stop everything that it started.
const SETTLE_TIME: Duration = Duration::from_secs(1);

pub struct Server {
    config: PathBuf,
    limits: Limits,
    /// None if a new worker could not be started.
    worker: Arc<Mutex<Option<Worker>>>,
}

/// Held while a query runs, and until the worker is ready for the next one.
type Turn = OwnedMutexGuard<Option<Worker>>;

/// Why a query did not get to its end.
enum Stopped {
    Time,
    Memory {
        used: u64,
    },
    Cancelled,
    /// The worker is gone.
    Died,
}

impl Server {
    pub async fn start(config: &Path, limits: Limits) -> Result<Arc<Self>, String> {
        let worker = Worker::start(config).await?;
        Ok(Arc::new(Server {
            config: config.into(),
            limits,
            worker: Arc::new(Mutex::new(Some(worker))),
        }))
    }

    /// The text blocks for the agent, or the text of the error. Returns at the
    /// deadline, whatever the query does. `cancelled` ends when nobody waits for
    /// the answer any more.
    pub async fn call(
        self: &Arc<Self>,
        request: Request,
        cancelled: impl Future<Output = ()>,
    ) -> Result<Vec<String>, String> {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(self.limits.time_s);
        let Ok(mut turn) = timeout_at(deadline, self.worker.clone().lock_owned()).await else {
            let stats = with_seconds(json!({}), start);
            return Err(OverBudget::never_started(&self.limits, stats).to_string());
        };
        if turn.is_none() {
            let worker = Worker::start(&self.config).await;
            *turn = Some(worker.map_err(|e| AgentError::internal(e).to_string())?);
        }
        let worker = turn.as_mut().expect("just started");

        let mut stats = json!({});
        let mut watch = tokio::time::interval(WATCH_INTERVAL);
        tokio::pin!(cancelled);
        let sent = worker.send(&request).await;
        let stopped = loop {
            if sent.is_err() {
                break Stopped::Died;
            }
            tokio::select! {
                line = worker.next_line() => match line {
                    Some(Line::Progress(now)) => stats = now,
                    Some(Line::Done(answer)) => {
                        tokio::spawn(self.clone().settle(turn));
                        return answer;
                    }
                    Some(_) => {}
                    None => break Stopped::Died,
                },
                _ = sleep_until(deadline) => break Stopped::Time,
                _ = watch.tick() => {
                    let used = worker.memory();
                    if used > self.limits.process_mb * MB {
                        break Stopped::Memory { used };
                    }
                }
                _ = &mut cancelled => break Stopped::Cancelled,
            }
        };

        let stats = with_seconds(stats, start);
        let error = match stopped {
            Stopped::Time => OverBudget::time(&self.limits, stats).to_string(),
            Stopped::Memory { used } => {
                OverBudget::process_memory(&self.limits, Some(used), stats).to_string()
            }
            Stopped::Cancelled => {
                AgentError::new("CANCELLED", "The call was cancelled.", None).to_string()
            }
            Stopped::Died => worker.last_words(&self.limits, stats).await,
        };
        // Takes a moment, which the agent does not have to wait for.
        tokio::spawn(self.clone().replace(turn));
        Err(error)
    }

    /// After a query that came to its end: keep the worker if it is fit for more.
    async fn settle(self: Arc<Self>, mut turn: Turn) {
        let worker = turn.as_mut().expect("it has just answered");
        let idle = timeout(SETTLE_TIME, worker.until_idle()).await;
        // Freed memory does not always go back to the operating system. The next
        // query should not have to pay for it.
        let small = worker.memory() < self.limits.process_mb * MB / 2;
        if idle != Ok(true) || !small {
            self.replace(turn).await;
        }
    }

    async fn replace(self: Arc<Self>, mut turn: Turn) {
        if let Some(mut worker) = turn.take() {
            // Fails only if it has already ended.
            let _ = worker.child.start_kill();
            // With gigabytes of temporary files this takes seconds, and the next
            // query does not have to wait for it.
            tokio::spawn(async move {
                let _ = worker.child.wait().await;
                let _ = tokio::fs::remove_dir_all(worker.temp_dir).await;
            });
        }
        // If this fails, the next call tries again and says why.
        *turn = Worker::start(&self.config).await.ok();
    }
}

fn with_seconds(mut stats: Value, start: Instant) -> Value {
    let seconds = start.elapsed().as_secs_f64();
    stats["seconds"] = json!((seconds * 100.0).round() / 100.0);
    stats
}

/// Ends on its own, and cleans up, when `stdin` is closed.
struct Worker {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    /// The worker makes it, and removes it when it ends on its own.
    temp_dir: PathBuf,
}

impl Worker {
    async fn start(config: &Path) -> Result<Self, String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let name = format!(
            "df-agent-{}-{}",
            std::process::id(),
            now.unwrap_or_default().as_nanos()
        );
        let temp_dir = std::env::temp_dir().join(name);
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut child = Command::new(exe)
            .arg("--config")
            .arg(config)
            .arg("--worker")
            .arg(&temp_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start a worker process: {e}"))?;
        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let mut worker = Worker {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            temp_dir,
        };
        match worker.next_line().await {
            Some(Line::Ready(ready)) => ready.map(|()| worker),
            _ => Err("the worker process ended before it was ready".into()),
        }
    }

    async fn send(&mut self, request: &Request) -> std::io::Result<()> {
        let mut line = serde_json::to_string(request)?;
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).await
    }

    /// None when the worker is gone.
    async fn next_line(&mut self) -> Option<Line> {
        let line = self.lines.next_line().await.ok()??;
        serde_json::from_str(&line).ok()
    }

    async fn until_idle(&mut self) -> bool {
        loop {
            match self.next_line().await {
                Some(Line::Idle) => return true,
                Some(_) => {}
                None => return false,
            }
        }
    }

    fn memory(&self) -> u64 {
        self.child.id().and_then(memory::used_by).unwrap_or(0)
    }

    /// What to tell the agent about a worker that ended in the middle of a query.
    async fn last_words(&mut self, limits: &Limits, stats: Value) -> String {
        use std::os::unix::process::ExitStatusExt;
        let Ok(Ok(status)) = timeout(Duration::from_secs(1), self.child.wait()).await else {
            let lost = AgentError::new("LOST", "The query was lost.", Some("Send it again."));
            return lost.to_string();
        };
        if status.signal() == Some(libc::SIGKILL) {
            return OverBudget::process_memory(limits, None, stats).to_string();
        }
        let message = format!("The query crashed the process that it ran in ({status}).");
        let hint = "The same query will crash again, so write it in another way. Other queries \
                    still work.";
        AgentError::new("CRASHED", message, Some(hint)).to_string()
    }
}
