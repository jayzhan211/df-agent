//! The server as a client sees it: time, memory of the process, calls at the
//! same time, crashes, and what it tells the agent about its limits.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

/// Never yields, so only killing its process stops it.
const ENDLESS: &str = "SELECT count(*) FROM generate_series(1, 10000000) a \
     JOIN generate_series(1, 10000000) b ON a.value * b.value % 7 = 3";

struct Client {
    server: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    last_id: u64,
    answers: HashMap<u64, Value>,
    /// The answer to `initialize`.
    info: Value,
    /// Holds the config, and the temporary files of the server.
    dir: TempDir,
}

impl Client {
    fn new(limits: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("df-agent.toml");
        std::fs::write(&config, format!("[limits]\n{limits}\n")).unwrap();
        std::fs::create_dir(dir.path().join("tmp")).unwrap();
        let mut server = Command::new(env!("CARGO_BIN_EXE_df-agent"))
            .arg("--config")
            .arg(&config)
            .env("TMPDIR", dir.path().join("tmp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut client = Client {
            stdin: server.stdin.take(),
            stdout: BufReader::new(server.stdout.take().unwrap()),
            server,
            last_id: 0,
            answers: HashMap::new(),
            info: Value::Null,
            dir,
        };
        let id = client.send(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"},
            }),
        );
        client.info = client.answer(id);
        client.write(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        client
    }

    fn write(&mut self, message: Value) {
        writeln!(self.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn send(&mut self, method: &str, params: Value) -> u64 {
        self.last_id += 1;
        let id = self.last_id;
        self.write(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        id
    }

    fn answer(&mut self, id: u64) -> Value {
        loop {
            if let Some(answer) = self.answers.remove(&id) {
                return answer;
            }
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).unwrap() > 0,
                "server ended"
            );
            let message: Value = serde_json::from_str(&line).unwrap();
            if let Some(id) = message["id"].as_u64() {
                self.answers.insert(id, message["result"].clone());
            }
        }
    }

    fn send_query(&mut self, sql: &str) -> u64 {
        self.send(
            "tools/call",
            json!({"name": "query", "arguments": {"sql": sql}}),
        )
    }

    /// The JSON in the first text block.
    fn summary(&mut self, id: u64) -> Value {
        let result = self.answer(id);
        let text = result["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap_or_else(|_| json!({"text": text}))
    }

    fn query(&mut self, sql: &str) -> Value {
        let id = self.send_query(sql);
        self.summary(id)
    }

    fn works(&mut self) {
        let reply = self.query("SELECT 1");
        assert_eq!(reply["returned_rows"], 1, "{reply}");
    }

    fn workers(&self) -> Vec<String> {
        let pid = self.server.id().to_string();
        let out = Command::new("pgrep").args(["-P", &pid]).output().unwrap();
        let out = String::from_utf8(out.stdout).unwrap();
        out.lines().map(str::to_string).collect()
    }

    fn temp_dir(&self) -> std::path::PathBuf {
        self.dir.path().join("tmp")
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

fn files_in(dir: &Path) -> usize {
    std::fs::read_dir(dir).unwrap().count()
}

/// Wait up to 5 s.
fn eventually(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(5), "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn time_is_limited() {
    let mut client = Client::new("time_s = 1");
    for _ in 0..2 {
        let start = Instant::now();
        let reply = client.query(ENDLESS);
        assert_eq!(reply["error"]["code"], "TIMEOUT", "{reply}");
        assert!(reply["stats"]["seconds"].as_f64() >= Some(1.0), "{reply}");
        assert!(reply["stats"]["scanned_mb"].is_number(), "{reply}");
        assert!(start.elapsed() < Duration::from_millis(1500));
        client.works();
        assert!(start.elapsed() < Duration::from_secs(3));
    }
    // The stopped worker left nothing behind.
    let temp_dir = client.temp_dir();
    eventually("one folder left", || files_in(&temp_dir) == 1);
    assert_eq!(client.workers().len(), 1);
}

#[test]
fn memory_of_the_process_is_limited() {
    let mut client = Client::new("process_mb = 400");
    // Window functions do not tell DataFusion what they hold.
    let window = "SELECT max(s) FROM (SELECT sum(value) OVER (PARTITION BY value % 2) s, \
         repeat('x', 100) t FROM generate_series(1, 30000000)) WHERE length(t) > 0";
    let reply = client.query(window);
    assert_eq!(reply["error"]["code"], "BUDGET_MEMORY", "{reply}");
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(message.contains("more than the 400 MB"), "{message}");
    client.works();
}

#[test]
fn calls_run_one_at_a_time() {
    let mut client = Client::new("time_s = 2");
    let first = client.send_query(ENDLESS);
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    let write = client.query("DROP TABLE t");
    assert_eq!(write["error"]["code"], "READ_ONLY");
    assert!(start.elapsed() < Duration::from_millis(500), "at once");
    // Starts when the first one is stopped, and has little time left.
    let second = client.send_query(ENDLESS);
    for id in [first, second] {
        let reply = client.summary(id);
        assert_eq!(reply["error"]["code"], "TIMEOUT", "{reply}");
        assert!(reply["stats"]["seconds"].as_f64() < Some(2.5), "{reply}");
    }
    let ids: Vec<_> = (0..5).map(|_| client.send_query("SELECT 1")).collect();
    for id in ids {
        assert_eq!(client.summary(id)["returned_rows"], 1);
    }
}

#[test]
fn a_cancelled_call_stops_the_query() {
    let mut client = Client::new("time_s = 30");
    let id = client.send_query(ENDLESS);
    std::thread::sleep(Duration::from_millis(300));
    client.write(json!({
        "jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id},
    }));
    let start = Instant::now();
    client.works();
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn the_server_outlives_its_worker() {
    let mut client = Client::new("time_s = 30");
    for (signal, expected) in [("-KILL", "BUDGET_MEMORY"), ("-ABRT", "crashed the process")] {
        let id = client.send_query(ENDLESS);
        std::thread::sleep(Duration::from_millis(300));
        for pid in client.workers() {
            let status = Command::new("kill").args([signal, &pid]).status().unwrap();
            assert!(status.success());
        }
        let reply = client.summary(id).to_string();
        assert!(reply.contains(expected), "{reply}");
        client.works();
    }
}

#[test]
fn nothing_is_left_when_the_server_ends() {
    for kill in [false, true] {
        let mut client = Client::new("time_s = 30");
        client.send_query(ENDLESS);
        std::thread::sleep(Duration::from_millis(300));
        let workers = client.workers();
        assert_eq!(workers.len(), 1);
        assert_eq!(files_in(&client.temp_dir()), 1);
        if kill {
            client.server.kill().unwrap();
        } else {
            client.stdin = None;
        }
        client.server.wait().unwrap();
        let temp_dir = client.temp_dir();
        eventually("temporary files left", || files_in(&temp_dir) == 0);
        eventually("worker left", || {
            let alive = Command::new("kill").args(["-0", &workers[0]]).output();
            !alive.unwrap().status.success()
        });
    }
}

#[test]
fn a_wrong_config_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("df-agent.toml");
    for (text, expected) in [
        ("[limits]\ntime_s = 0", "time_s must be above 0"),
        ("[[table]]\nname = \"a\"\npath = \"nope.csv\"", "nope.csv"),
    ] {
        std::fs::write(&config, text).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_df-agent"));
        command.arg("--config").arg(&config);
        let temp_dir = dir.path().join("tmp");
        std::fs::create_dir_all(&temp_dir).unwrap();
        let out = command.env("TMPDIR", &temp_dir).output().unwrap();
        assert_eq!(files_in(&temp_dir), 0);
        assert!(!out.status.success());
        let error = String::from_utf8(out.stderr).unwrap();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn the_agent_is_told_the_limits_and_can_estimate() {
    let mut client = Client::new("scan_mb = 3\ntime_s = 9");
    let instructions = client.info["instructions"].as_str().unwrap();
    for expected in ["at most 3 MB", "9 seconds", "estimate"] {
        assert!(instructions.contains(expected), "{instructions}");
    }
    let estimate = |sql: &str| json!({"name": "estimate", "arguments": {"sql": sql}});
    let id = client.send("tools/call", estimate("SELECT 1"));
    let reply = client.summary(id);
    assert_eq!(reply["scan_limit_mb"], 3, "{reply}");
    assert_eq!(reply["within_limit"], true, "{reply}");
    let id = client.send("tools/call", estimate("DROP TABLE t"));
    assert_eq!(client.summary(id)["error"]["code"], "READ_ONLY");
}
