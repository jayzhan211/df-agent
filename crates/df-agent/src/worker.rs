//! Queries run in a worker process, because a query that does not yield cannot
//! be stopped in any other way than by killing its process. (The nested loop
//! join of DataFusion 56 can go on for hours inside a single poll.)
//!
//! This is the worker's side: it reads one [`Request`] per line from stdin and
//! writes [`Line`]s to stdout. `server.rs` has the other side.

use std::fs::DirBuilder;
use std::io::{BufRead, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use df_agent_core::{AgentError, Result, Sandbox};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    ListTables,
    DescribeTable { table: String, columns: Vec<String> },
    Query { sql: String },
    Estimate { sql: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Line {
    /// The tables are there. Or the config is wrong, and the worker ends.
    Ready(Result<(), String>),
    /// What the query has used so far.
    Progress(Value),
    /// The text blocks for the agent, or the text of the error.
    Done(Result<Vec<String>, String>),
    /// Nothing of the query is running any more.
    Idle,
}

/// Until stdin ends. Temporary files go to `temp_dir`.
pub fn run(config: &Path, temp_dir: &Path) -> std::io::Result<()> {
    // Other users of this machine must not see what is in the files.
    DirBuilder::new().mode(0o700).create(temp_dir)?;
    let runtime = tokio::runtime::Runtime::new()?;
    let sandbox = match runtime.block_on(Sandbox::open(config, temp_dir)) {
        Ok(sandbox) => Arc::new(sandbox),
        Err(e) => {
            std::fs::remove_dir_all(temp_dir)?;
            return send(&Line::Ready(Err(e.to_string())));
        }
    };
    send(&Line::Ready(Ok(())))?;

    // Threads of their own: a query can keep all threads of the runtime busy.
    std::thread::spawn({
        let sandbox = sandbox.clone();
        move || loop {
            std::thread::sleep(PROGRESS_INTERVAL);
            // Fails when the server is gone, which the other thread sees too.
            if let Some(stats) = sandbox.stats() {
                let _ = send(&Line::Progress(stats));
            }
        }
    });
    let (requests, queue) = std::sync::mpsc::channel();
    let temp_dir = temp_dir.to_path_buf();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(|l| l.ok()) {
            let request = serde_json::from_str::<Request>(&line).expect("sent by server.rs");
            let _ = requests.send(request);
        }
        // The server is gone. Do not wait for a running query.
        let _ = std::fs::remove_dir_all(temp_dir);
        std::process::exit(0);
    });

    for request in queue {
        let sandbox = sandbox.clone();
        let answer = runtime.block_on(runtime.spawn(async move {
            match request {
                Request::ListTables => sandbox.list_tables().await,
                Request::DescribeTable { table, columns } => {
                    sandbox.describe_table(&table, &columns).await
                }
                Request::Query { sql } => sandbox.query(&sql).await,
                Request::Estimate { sql } => sandbox.estimate(&sql).await,
            }
        }));
        send(&Line::Done(match answer {
            Ok(answer) => answer.map_err(|e| e.to_reply()),
            Err(panic) => {
                let message = format!("The query failed with an internal error: {panic}");
                Err(AgentError::internal(message).to_string())
            }
        }))?;
        while runtime.metrics().num_alive_tasks() > 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        send(&Line::Idle)?;
    }
    Ok(())
}

fn send(line: &Line) -> std::io::Result<()> {
    let mut text = serde_json::to_string(line)?;
    text.push('\n');
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}
