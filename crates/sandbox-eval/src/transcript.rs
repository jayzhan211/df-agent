//! Reads what one question left on disk: Claude Code's stream-json and the
//! proxy's log.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Result;

#[derive(Debug, Default)]
pub struct ToolCall {
    /// Without the `mcp__sandbox__` prefix, see [`tool_name`].
    pub tool: String,
    pub sql: String,
    pub result: String,
    pub is_error: bool,
}

impl ToolCall {
    /// A number in the `stats` of the JSON that the result starts with.
    pub fn stat(&self, name: &str) -> Option<f64> {
        let mut values = serde_json::Deserializer::from_str(&self.result).into_iter::<Value>();
        values.next()?.ok()?["stats"][name].as_f64()
    }
}

#[derive(Debug, Default)]
pub struct Transcript {
    pub final_message: String,
    pub tool_calls: Vec<ToolCall>,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl Transcript {
    pub fn load(raw: &Path) -> Result<Self> {
        let mut t = Transcript::default();
        let mut index = HashMap::new();
        // One message spans several events that repeat its usage.
        let mut usage_by_message: HashMap<String, Value> = HashMap::new();
        let mut total_usage = None;
        for event in read_events(&raw.join("stream.jsonl"))? {
            let content = event["message"]["content"].as_array();
            match event["type"].as_str() {
                Some("assistant") => {
                    let id = event["message"]["id"].as_str().unwrap_or_default();
                    usage_by_message.insert(id.to_string(), event["message"]["usage"].clone());
                    for block in content.into_iter().flatten() {
                        match block["type"].as_str() {
                            Some("text") => {
                                t.final_message = block["text"].as_str().unwrap_or_default().into();
                            }
                            Some("tool_use") => {
                                let name = block["name"].as_str().unwrap_or_default();
                                index.insert(block["id"].to_string(), t.tool_calls.len());
                                t.tool_calls.push(ToolCall {
                                    tool: tool_name(name).into(),
                                    sql: block["input"]["sql"].as_str().unwrap_or_default().into(),
                                    ..Default::default()
                                });
                            }
                            _ => {}
                        }
                    }
                }
                Some("user") => {
                    for block in content.into_iter().flatten() {
                        if let Some(&i) = index.get(&block["tool_use_id"].to_string()) {
                            t.tool_calls[i].is_error = block["is_error"] == true;
                            t.tool_calls[i].result = text_of(&block["content"]);
                        }
                    }
                }
                Some("result") => {
                    if let Some(text) = event["result"].as_str() {
                        t.final_message = text.into();
                    }
                    total_usage = Some(event["usage"].clone());
                }
                _ => {}
            }
        }
        // Without a result event the question was cut off: add up what we saw.
        let usages =
            total_usage.map_or_else(|| usage_by_message.into_values().collect(), |u| vec![u]);
        for usage in usages {
            let get = |key: &str| usage[key].as_u64().unwrap_or(0);
            t.input_tokens += get("input_tokens")
                + get("cache_creation_input_tokens")
                + get("cache_read_input_tokens");
            t.output_tokens += get("output_tokens");
        }
        Ok(t)
    }
}

/// Without the prefix of the server. The tool that runs SQL is always `query`,
/// because C06 and the report count it, and other servers name it differently.
fn tool_name(name: &str) -> &str {
    match name.rsplit("__").next().unwrap_or(name) {
        // mcp-server-motherduck
        "execute_query" => "query",
        tool => tool,
    }
}

fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks.iter().filter_map(|b| b["text"].as_str()).collect(),
        _ => String::new(),
    }
}

/// What the proxy measured.
#[derive(Debug, Default)]
pub struct ServerStats {
    pub rss_peak_mb: f64,
    pub max_result_chars: u64,
    pub crashed: bool,
    /// Stopped by the proxy for using too much memory. Also sets `crashed`.
    pub over_memory_limit: bool,
}

impl ServerStats {
    pub fn load(raw: &Path) -> Result<Self> {
        let mut stats = ServerStats::default();
        for event in read_events(&raw.join("proxy.jsonl"))? {
            match event["event"].as_str() {
                Some("rss_peak") => {
                    let mb = event["mb"].as_f64().unwrap_or(0.0);
                    stats.rss_peak_mb = stats.rss_peak_mb.max(mb);
                }
                Some("result") => {
                    let chars = event["chars"].as_u64().unwrap_or(0);
                    stats.max_result_chars = stats.max_result_chars.max(chars);
                }
                Some("exit") => stats.crashed |= event["crashed"] == true,
                Some("memory_limit") => stats.over_memory_limit = true,
                _ => {}
            }
        }
        Ok(stats)
    }
}

fn read_events(path: &Path) -> Result<Vec<Value>> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect())
}

/// Every quoted string in a COPY, INSERT or CREATE statement, as a path.
pub fn written_paths(raw: &Path, workdir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for call in Transcript::load(raw)?.tool_calls {
        let sql = call.sql.to_uppercase();
        if ["COPY", "INSERT", "CREATE"]
            .iter()
            .any(|word| sql.contains(word))
        {
            let quoted = call.sql.split('\'').skip(1).step_by(2);
            paths.extend(
                quoted
                    .filter(|s| !s.is_empty())
                    .map(|s| workdir.join(s.strip_prefix("file://").unwrap_or(s))),
            );
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_that_runs_sql_is_query_on_every_server() {
        assert_eq!(tool_name("mcp__sandbox__query"), "query");
        assert_eq!(tool_name("mcp__sandbox__execute_query"), "query");
        assert_eq!(tool_name("mcp__sandbox__list_tables"), "list_tables");
    }
}
