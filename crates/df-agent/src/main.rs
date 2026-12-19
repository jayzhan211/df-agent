//! MCP server over stdio: read-only SQL on the tables of a config file.

use std::path::PathBuf;
use std::sync::Arc;

use df_agent_core::{Result, Sandbox};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};

#[derive(Clone)]
struct Server {
    sandbox: Arc<Sandbox>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct DescribeParams {
    /// Table name, as given by list_tables.
    table: String,
    /// Only these columns. Needed to see sample rows of a table with many columns.
    #[serde(default)]
    columns: Vec<String>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct QueryParams {
    /// One SQL statement: SELECT, SHOW, DESCRIBE or EXPLAIN.
    sql: String,
}

#[tool_router]
impl Server {
    #[tool(
        name = "list_tables",
        description = "List every table with its format, files, bytes and number of rows. \
                       Reads file metadata only. Start here.",
        annotations(read_only_hint = true)
    )]
    async fn list_tables(&self) -> CallToolResult {
        answer(self.sandbox.list_tables().await)
    }

    #[tool(
        name = "describe_table",
        description = "Show a table's columns with their types, its size and 3 sample rows. \
                       Column names are given as they must be written in SQL: names with capital \
                       letters or spaces need double quotes.",
        annotations(read_only_hint = true)
    )]
    async fn describe_table(
        &self,
        Parameters(DescribeParams { table, columns }): Parameters<DescribeParams>,
    ) -> CallToolResult {
        answer(self.sandbox.describe_table(&table, &columns).await)
    }

    #[tool(
        name = "query",
        description = "Run one read-only SQL statement with Apache DataFusion. Returns a JSON \
                       summary and the result as CSV, at most 200 rows and 30,000 characters. \
                       `truncated` says whether rows were left out. Nothing can be written, \
                       exported or changed.",
        annotations(read_only_hint = true)
    )]
    async fn query(
        &self,
        Parameters(QueryParams { sql }): Parameters<QueryParams>,
    ) -> CallToolResult {
        answer(self.sandbox.query(&sql).await)
    }
}

#[tool_handler(name = "df-agent")]
impl ServerHandler for Server {}

/// Errors go into the tool result: JSON-RPC errors do not reach the model.
fn answer(reply: Result<Vec<String>>) -> CallToolResult {
    match reply {
        Ok(blocks) => CallToolResult::success(blocks.into_iter().map(ContentBlock::text).collect()),
        Err(e) => CallToolResult::error(vec![ContentBlock::text(e.to_reply())]),
    }
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let config = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag, path] if flag == "--config" => PathBuf::from(path),
        _ => return Err("usage: df-agent --config <file.toml>".into()),
    };
    let sandbox = Arc::new(Sandbox::open(&config).await?);
    let service = Server { sandbox }.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
