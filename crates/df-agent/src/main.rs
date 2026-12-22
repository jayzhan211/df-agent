//! MCP server over stdio: read-only SQL on the tables of a config file.

mod memory;
mod server;
mod worker;

use std::path::Path;
use std::sync::Arc;

use df_agent_core::{Config, Limits};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use server::Server;
use worker::Request;

#[derive(Clone)]
struct Tools {
    server: Arc<Server>,
    /// For the agent, about all tools.
    instructions: Arc<String>,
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

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct EstimateParams {
    /// One SQL statement, as it would be sent to query.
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
                       `truncated` says whether rows were left out. Nothing can be written, \
                       exported or changed.",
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

    #[tool(
        name = "estimate",
        description = "Without running a SQL statement, estimate how many MB it would read from \
                       the files, and whether that is within the limit of this server. Reads \
                       file metadata only.",
        annotations(read_only_hint = true)
    )]
    async fn estimate(
        &self,
        Parameters(EstimateParams { sql }): Parameters<EstimateParams>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        if let Err(e) = df_agent_core::check(&sql) {
            return CallToolResult::error(vec![ContentBlock::text(e.to_reply())]);
        }
        self.call(Request::Estimate { sql }, context).await
    }
}

#[tool_handler]
impl ServerHandler for Tools {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder().enable_tools().build();
        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new("df-agent", env!("CARGO_PKG_VERSION")))
            .with_instructions(self.instructions.as_str())
    }
}

/// What every agent should know before its first call. The limits are those of
/// the config.
fn instructions(limits: &Limits) -> String {
    format!(
        "Read-only SQL with Apache DataFusion on local Parquet, CSV and JSON files.\n\
         \n\
         - Every call may read at most {scan} MB from the files, use {memory} MB of memory \
         (sorts and aggregations can go on with {disk} MB of temporary files) and take {time} \
         seconds. A query that goes over is stopped and returns no rows.\n\
         - estimate tells how many MB a query would read, and whether that is within the limit, \
         without running it.\n\
         - The SQL is close to PostgreSQL's. Names with capital letters need double quotes, as \
         describe_table writes them. For the time between two timestamps, subtract them; \
         date_part('epoch', t) gives seconds. There is no date_diff or unix_timestamp.",
        scan = limits.scan_mb,
        memory = limits.memory_mb,
        disk = limits.temp_disk_mb,
        time = limits.time_s,
    )
}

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
    let tools = Tools {
        server,
        instructions: Arc::new(instructions(&limits)),
    };
    let service = tools.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
