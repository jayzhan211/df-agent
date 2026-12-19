//! Bare DataFusion MCP server: the control group of the eval.
//!
//! One tool, `query(sql)`, over stdio. Deliberately has no result cap, no
//! budget, no read-only check and no error rewriting. Do not add any here:
//! later milestones are measured against this server.

mod tables;

use std::path::PathBuf;

use datafusion::arrow::array::{ArrayRef, RecordBatch, StringArray};
use datafusion::arrow::csv::WriterBuilder;
use datafusion::arrow::datatypes::{DataType, Field, Schema};
use datafusion::arrow::util::display::{ArrayFormatter, FormatOptions};
use datafusion::error::{DataFusionError, Result};
use datafusion::prelude::{SessionConfig, SessionContext};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ServiceExt, tool, tool_router};

#[derive(Clone)]
struct Baseline {
    ctx: SessionContext,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct QueryParams {
    /// SQL statement to run.
    sql: String,
}

#[tool_router(server_handler)]
impl Baseline {
    #[tool(
        name = "query",
        description = "Run a SQL statement with Apache DataFusion and return the result as CSV."
    )]
    async fn query(
        &self,
        Parameters(QueryParams { sql }): Parameters<QueryParams>,
    ) -> CallToolResult {
        match run(&self.ctx, &sql).await {
            Ok(csv) => CallToolResult::success(vec![ContentBlock::text(csv)]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e.to_string())]),
        }
    }
}

async fn run(ctx: &SessionContext, sql: &str) -> Result<String> {
    let df = ctx.sql(sql).await?;
    let schema = df.schema().as_arrow().clone();
    let mut batches = df.collect().await?;
    if schema.fields().is_empty() {
        // SET, CREATE TABLE and the like succeed without a result.
        return Ok(String::new());
    }
    if batches.is_empty() {
        // Still emit the header line.
        batches.push(RecordBatch::new_empty(schema.into()));
    }
    to_csv(&batches)
}

fn to_csv(batches: &[RecordBatch]) -> Result<String> {
    let mut out = Vec::new();
    let mut writer = WriterBuilder::new().with_header(true).build(&mut out);
    for batch in batches {
        writer.write(&stringify_nested(batch)?)?;
    }
    drop(writer);
    String::from_utf8(out).map_err(|e| DataFusionError::External(Box::new(e)))
}

/// The Arrow CSV writer rejects nested types, so render those columns as text.
fn stringify_nested(batch: &RecordBatch) -> Result<RecordBatch> {
    let options = FormatOptions::default().with_display_error(true);
    let mut fields = Vec::with_capacity(batch.num_columns());
    let mut columns: Vec<ArrayRef> = Vec::with_capacity(batch.num_columns());
    for (field, column) in batch.schema().fields().iter().zip(batch.columns()) {
        if is_nested(field.data_type()) {
            let formatter = ArrayFormatter::try_new(column, &options)?;
            let text: StringArray = (0..column.len())
                .map(|i| column.is_valid(i).then(|| formatter.value(i).to_string()))
                .collect();
            fields.push(Field::new(field.name(), DataType::Utf8, true));
            columns.push(std::sync::Arc::new(text));
        } else {
            fields.push(field.as_ref().clone());
            columns.push(column.clone());
        }
    }
    Ok(RecordBatch::try_new(Schema::new(fields).into(), columns)?)
}

fn is_nested(data_type: &DataType) -> bool {
    match data_type {
        DataType::Dictionary(_, value) => is_nested(value),
        other => other.is_nested(),
    }
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let data_dir = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag, dir] if flag == "--data-dir" => PathBuf::from(dir).canonicalize()?,
        _ => return Err("usage: baseline-mcp --data-dir <dir>".into()),
    };

    // Same as datafusion-cli: without it SHOW TABLES fails and an agent that
    // only has `query` cannot discover any table.
    let config = SessionConfig::new().with_information_schema(true);
    let ctx = SessionContext::new_with_config(config);
    tables::register_all(&ctx, &data_dir).await?;

    let service = Baseline { ctx }.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
