//! MCP server over stdio: read-only SQL on the tables of a config file.

mod memory;
mod server;
mod worker;

use std::path::Path;
use std::sync::Arc;

use df_agent_core::Config;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use server::Server;
use worker::Request;

#[derive(Clone)]
struct Tools {
    server: Arc<Server>,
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

impl Tools {
    /// Errors go into the tool result: JSON-RPC errors do not reach the model.
    async fn call(&self, request: Request, context: RequestContext<RoleServer>) -> CallToolResult {
        let text = |blocks: Vec<String>| blocks.into_iter().map(ContentBlock::text).collect();
        match self.server.call(request, context.ct.cancelled()).await {
            Ok(blocks) => CallToolResult::success(text(blocks)),
            Err(error) => CallToolResult::error(text(vec![error])),
        }
    }
}

#[tool_router]
impl Tools {
    #[tool(
        name = "list_tables",
        description = "List every table with its format, files, bytes and number of rows. \
                       Reads file metadata only. Start here.",
        annotations(read_only_hint = true)
    )]
    async fn list_tables(&self, context: RequestContext<RoleServer>) -> CallToolResult {
        self.call(Request::ListTables, context).await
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
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        self.call(Request::DescribeTable { table, columns }, context)
            .await
    }

    #[tool(
        name = "query",
        description = "Run one read-only SQL statement with Apache DataFusion. Returns a JSON \
                       summary and the result as CSV, at most 200 rows and 30,000 characters. \
                       `truncated` says whether rows were left out. A query that needs too much \
                       memory, reads too much or takes too long is stopped with BUDGET_MEMORY, \
                       BUDGET_SCAN or TIMEOUT; `stats` says what a query used. Queries run one \
                       at a time. Nothing can be written, exported or changed.",
        annotations(read_only_hint = true)
    )]
    async fn query(
        &self,
        Parameters(QueryParams { sql }): Parameters<QueryParams>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        // At once, also while another query is running.
        if let Err(e) = df_agent_core::check(&sql) {
            return CallToolResult::error(vec![ContentBlock::text(e.to_reply())]);
        }
        self.call(Request::Query { sql }, context).await
    }
}

#[tool_handler(name = "df-agent")]
impl ServerHandler for Tools {}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["--config", config] => serve(config.as_ref()),
        // Started by the server.
        ["--config", config, "--worker", temp_dir] => {
            Ok(worker::run(config.as_ref(), temp_dir.as_ref())?)
        }
        _ => Err("usage: df-agent --config <file.toml>".into()),
    }
}

#[tokio::main]
async fn serve(config: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let limits = Config::load(config)?.limits;
    let server = Server::start(config, limits).await?;
    let service = Tools { server }.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
