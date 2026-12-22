//! Read-only SQL on local files for AI agents.
//!
//! Every reply is small enough for an agent's context, and nothing that an
//! agent sends can change data. Every query has a limit on memory, bytes read,
//! time and temporary disk space. Errors are JSON with a code.

mod agent_error;
mod budget;
mod config;
mod estimate;
mod metered;
mod output;
mod read_only;
mod tables;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use datafusion::arrow::datatypes::Schema;
use datafusion::common::TableReference;
use datafusion::common::stats::Precision;
use datafusion::common::tree_node::TreeNode;
use datafusion::common::utils::quote_identifier;
use datafusion::datasource::physical_plan::FileScanConfig;
use datafusion::datasource::source::DataSourceExec;
use datafusion::error::DataFusionError;
use datafusion::logical_expr::{LogicalPlan, SkipType};
use datafusion::physical_plan::ExecutionPlan;
use datafusion::physical_plan::statistics::{StatisticsArgs, StatisticsContext};
use datafusion::prelude::{DataFrame, SessionConfig, SessionContext};
use datafusion::sql::parser::Statement;
use serde_json::{Map, Value, json};

use budget::Usage;
use output::to_csv;
use tables::TableInfo;

pub use agent_error::AgentError;
pub use budget::OverBudget;
pub use config::{Config, Limits};

/// Characters in one reply, everything included.
pub const MAX_REPLY_CHARS: usize = 30_000;
/// Rows in one query result.
pub const MAX_ROWS: usize = 200;
/// Characters in one cell.
pub const MAX_CELL_CHARS: usize = 200;
/// A query plan is a single cell, and useless when cut short.
const MAX_PLAN_CHARS: usize = 10_000;
/// Set aside for everything but rows and warnings.
const SUMMARY_CHARS: usize = 1_000;
/// With more columns, leave out the sample rows and ask to pick columns.
const WIDE_COLUMNS: usize = 30;
const SAMPLE_ROWS: usize = 3;
const MB: u64 = 1 << 20;

/// Pages of a result in no fixed order can overlap: in the eval, page 2 of
/// `SELECT "WatchID" FROM hits` did not continue page 1 in 3 of 15 tries.
const PAGING_WARNING: &str = "OFFSET without ORDER BY: the rows come in no fixed order, so \
     another page can repeat rows or miss some. ORDER BY columns that make every row unique.";

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug)]
pub enum Error {
    /// The statement would write, or change the session.
    ReadOnly,
    /// The query hit one of its limits.
    OverBudget(Box<OverBudget>),
    /// A mistake in the request, as the agent gets it.
    Agent(Box<AgentError>),
    DataFusion(DataFusionError),
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::ReadOnly => write!(f, "{}", AgentError::read_only()),
            Error::OverBudget(e) => write!(f, "{e}"),
            Error::Agent(e) => write!(f, "{e}"),
            Error::DataFusion(e) => write!(f, "{e}"),
            Error::Other(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<DataFusionError> for Error {
    fn from(e: DataFusionError) -> Self {
        Error::DataFusion(e)
    }
}

impl From<datafusion::arrow::error::ArrowError> for Error {
    fn from(e: datafusion::arrow::error::ArrowError) -> Self {
        Error::DataFusion(e.into())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl From<AgentError> for Error {
    fn from(e: AgentError) -> Self {
        Error::Agent(Box::new(e))
    }
}

impl Error {
    /// The JSON for the agent, within [`MAX_REPLY_CHARS`].
    pub fn to_reply(&self) -> String {
        let text = match self {
            Error::ReadOnly | Error::OverBudget(_) | Error::Agent(_) => self.to_string(),
            Error::DataFusion(e) => AgentError::from_datafusion(e, &Default::default()).to_string(),
            Error::Other(message) => AgentError::internal(message).to_string(),
        };
        // Leaves room for the note about what was cut.
        output::cut(text, MAX_REPLY_CHARS - 100).0
    }
}

/// Refuse a statement that does not only read, without running it.
pub fn check(sql: &str) -> Result<()> {
    read_only::parse(sql).map(drop)
}

/// Runs one query at a time. What it does not do is to stop one that takes too
/// long, or that needs memory which DataFusion does not account for.
pub struct Sandbox {
    tables: Tables,
    limits: Limits,
    temp_dir: PathBuf,
    /// Of the running query.
    usage: Mutex<Option<Arc<Usage>>>,
}

/// What the agent can query. The methods take the session to use, which has the
/// limits of one call.
struct Tables {
    ctx: SessionContext,
    tables: Vec<TableInfo>,
}

/// Where a table's data is and how much there is.
struct Size {
    files: usize,
    bytes: u64,
    rows: Precision<usize>,
}

impl Sandbox {
    /// Register the tables of a config file. Its paths are relative to it.
    /// Queries that need more memory than they may use put files in `temp_dir`.
    pub async fn open(config_path: &Path, temp_dir: &Path) -> Result<Self> {
        let config = Config::load(config_path)?;
        let base = config_path.parent().unwrap_or(Path::new(""));
        let options = SessionConfig::new().with_information_schema(true);
        let ctx = SessionContext::new_with_config(options);
        let tables = tables::register_all(&ctx, &config, base).await?;
        Ok(Sandbox {
            tables: Tables { ctx, tables },
            limits: config.limits,
            temp_dir: temp_dir.into(),
            usage: Mutex::default(),
        })
    }

    /// A summary as JSON, then one CSV line per table.
    pub async fn list_tables(&self) -> Result<Vec<String>> {
        self.run(async |ctx| self.tables.list(ctx).await).await
    }

    /// A summary as JSON, then the columns, then sample rows as CSV.
    pub async fn describe_table(&self, table: &str, columns: &[String]) -> Result<Vec<String>> {
        self.run(async |ctx| self.tables.describe(ctx, table, columns).await)
            .await
    }

    /// A summary as JSON, then the rows as CSV.
    pub async fn query(&self, sql: &str) -> Result<Vec<String>> {
        let statement = read_only::parse(sql)?;
        self.run(async |ctx| self.tables.query(ctx, statement).await)
            .await
    }

    /// How much the query would read, and whether that is within the limit,
    /// without running it. A summary as JSON.
    pub async fn estimate(&self, sql: &str) -> Result<Vec<String>> {
        let statement = read_only::parse(sql)?;
        let limit = self.limits.scan_mb;
        self.run(async |ctx| self.tables.estimate(ctx, statement, limit).await)
            .await
    }

    /// What the running query has used so far.
    pub fn stats(&self) -> Option<Value> {
        let usage = self.usage.lock().expect("no panic while locked");
        usage.as_ref().map(|u| u.stats())
    }

    fn set_usage(&self, usage: Option<Arc<Usage>>) {
        *self.usage.lock().expect("no panic while locked") = usage;
    }

    async fn run(
        &self,
        work: impl AsyncFnOnce(&SessionContext) -> Result<Reply>,
    ) -> Result<Vec<String>> {
        let usage = Arc::new(Usage::new(self.limits));
        self.set_usage(Some(usage.clone()));
        let ctx = usage.session(&self.tables.ctx, &self.temp_dir)?;
        let reply = work(&ctx).await;
        self.set_usage(None);
        match reply {
            Ok(reply) => Ok(reply.into_blocks(usage.stats())),
            Err(e) => Err(self.explain(usage.explain(e))),
        }
    }

    /// An error of DataFusion as the agent gets it, with the names that the
    /// session knows to suggest from.
    fn explain(&self, error: Error) -> Error {
        let Error::DataFusion(error) = error else {
            return error;
        };
        let state = self.tables.ctx.state();
        let functions = state.scalar_functions().keys();
        let functions = functions.chain(state.aggregate_functions().keys());
        let known = agent_error::Known {
            tables: self.tables.tables.iter().map(|t| t.name.clone()).collect(),
            functions: functions
                .chain(state.window_functions().keys())
                .cloned()
                .collect(),
        };
        AgentError::from_datafusion(&error, &known).into()
    }
}

impl Tables {
    async fn list(&self, ctx: &SessionContext) -> Result<Reply> {
        let warnings = tables::limited(self.tables.iter().flat_map(|t| &t.warnings));
        let max_chars = MAX_REPLY_CHARS - SUMMARY_CHARS - json_chars(&warnings);
        let mut csv = String::from("table,format,path,files,bytes,rows\n");
        let mut unknown_rows = false;
        let mut listed = 0;
        for table in &self.tables {
            let size = size_of(ctx, &table.name).await?;
            let path = table.path.as_ref().map(|p| p.display().to_string());
            let line = format!(
                "{},{},{},{},{},{}\n",
                output::escape(&quote_identifier(&table.name)),
                table.format,
                path.map(|p| output::escape(&p)).unwrap_or_default(),
                size.files,
                size.bytes,
                rows_text(&size.rows),
            );
            if csv.chars().count() + line.chars().count() > max_chars {
                break;
            }
            csv.push_str(&line);
            listed += 1;
            unknown_rows |= size.rows == Precision::Absent;
        }
        let mut hints = Vec::new();
        if listed < self.tables.len() {
            hints.push(
                "Not all tables fit. For the others query information_schema.tables.".to_string(),
            );
        }
        if unknown_rows {
            hints.push(
                "rows is empty where the files do not store it (CSV, JSON); use SELECT COUNT(*)."
                    .into(),
            );
        }
        let mut summary = Map::new();
        summary.insert("tables".into(), json!(self.tables.len()));
        Ok(Reply {
            summary,
            hints,
            warnings,
            blocks: vec![csv],
        })
    }

    async fn describe(
        &self,
        ctx: &SessionContext,
        table: &str,
        columns: &[String],
    ) -> Result<Reply> {
        let info = self.find_table(table)?;
        let frame = ctx.table(TableReference::bare(info.name.as_str())).await?;
        let schema = frame.schema().as_arrow().clone();
        let picked = match columns {
            [] => (0..schema.fields().len()).collect(),
            names => names
                .iter()
                .map(|name| find_column(&schema, name))
                .collect::<Result<Vec<_>>>()?,
        };
        let size = size_of(ctx, &info.name).await?;

        let mut summary = Map::new();
        summary.insert("table".into(), json!(quote_identifier(&info.name)));
        summary.insert("format".into(), json!(info.format));
        summary.insert("files".into(), json!(size.files));
        summary.insert("bytes".into(), json!(size.bytes));
        summary.insert("rows".into(), rows_json(&size.rows));
        summary.insert("columns".into(), json!(schema.fields().len()));
        let mut hints = Vec::new();
        if size.rows == Precision::Absent {
            hints.push("The files do not store the number of rows; use SELECT COUNT(*).".into());
        }

        let mut lines = String::from("-- column names as they must be written in SQL\n");
        let max_chars = MAX_REPLY_CHARS / 2;
        let mut listed = 0;
        for &i in &picked {
            let field = schema.field(i);
            let (data_type, _) = output::cut(field.data_type().to_string(), 1_000);
            let not_null = if field.is_nullable() { "" } else { " NOT NULL" };
            let line = format!("{} {data_type}{not_null}\n", quote_identifier(field.name()));
            if lines.chars().count() + line.chars().count() > max_chars {
                break;
            }
            lines.push_str(&line);
            listed += 1;
        }
        if listed < picked.len() {
            hints.push(format!(
                "Only {listed} of {} columns fit. For the others query information_schema.columns.",
                picked.len()
            ));
        }

        let mut blocks = vec![lines];
        if picked.len() > WIDE_COLUMNS {
            hints.push("To see sample rows, name the columns you need in `columns`.".into());
        } else {
            let names: Vec<&str> = picked
                .iter()
                .map(|&i| schema.field(i).name().as_str())
                .collect();
            let sample = frame.select_columns(&names)?.limit(0, Some(SAMPLE_ROWS))?;
            let csv = to_csv(
                &schema.project(&picked)?,
                &sample.collect().await?,
                SAMPLE_ROWS,
                MAX_CELL_CHARS,
                MAX_REPLY_CHARS / 4,
            )?;
            blocks.push(format!("-- sample rows\n{}", csv.text));
        }
        Ok(Reply {
            summary,
            hints,
            warnings: info.warnings.clone(),
            blocks,
        })
    }

    /// As `query` runs it.
    async fn plan(&self, ctx: &SessionContext, statement: Statement) -> Result<Planned> {
        let state = ctx.state();
        let uses = state.resolve_table_references(&statement)?;
        let mut warnings = tables::warnings_for(&self.tables, &uses);
        let plan = state.statement_to_plan(statement).await?;
        read_only::check_plan(&plan)?;
        if pages_in_no_order(&plan) {
            warnings.push(PAGING_WARNING.into());
        }

        let is_plan = matches!(plan, LogicalPlan::Explain(_) | LogicalPlan::Analyze(_));
        // DESCRIBE. Like EXPLAIN it must stay the root of the plan, and it is short.
        let limited = !is_plan && !matches!(plan, LogicalPlan::Show(_));
        let mut frame = DataFrame::new(state, plan);
        if limited {
            // One more than is shown, to know whether there are more. As a part
            // of the plan, so that DataFusion can stop early.
            frame = frame.limit(0, Some(MAX_ROWS + 1))?;
        }
        Ok(Planned {
            frame,
            warnings,
            is_plan,
            limited,
        })
    }

    async fn estimate(
        &self,
        ctx: &SessionContext,
        statement: Statement,
        limit_mb: u64,
    ) -> Result<Reply> {
        let Planned {
            frame, warnings, ..
        } = self.plan(ctx, statement).await?;
        let plan = frame.create_physical_plan().await?;
        let found = estimate::estimate(&plan, &ctx.runtime_env()).await?;
        let within = found.bytes <= limit_mb * MB;

        let mut summary = Map::new();
        summary.insert("files".into(), json!(found.files));
        if found.row_groups + found.row_groups_skipped > 0 {
            summary.insert("row_groups".into(), json!(found.row_groups));
            summary.insert("row_groups_skipped".into(), json!(found.row_groups_skipped));
        }
        let mb = found.bytes as f64 / MB as f64;
        summary.insert(
            "estimated_scan_mb".into(),
            json!((mb * 10.0).round() / 10.0),
        );
        summary.insert("scan_limit_mb".into(), json!(limit_mb));
        summary.insert("within_limit".into(), json!(within));
        let mut hints = vec![
            "The query was not run. estimated_scan_mb is the most it reads from the files: for \
             Parquet the columns it uses, in the row groups whose statistics may match its \
             filters; for CSV and JSON the whole files. Memory and time are not estimated."
                .to_string(),
        ];
        if found.stops_early {
            hints.push(
                "It can stop as soon as it has the rows that its LIMIT asks for, or the 200 rows \
                 that query returns, so it may read much less."
                    .into(),
            );
        }
        if !within {
            hints.push(format!(
                "If it reads more than {limit_mb} MB it is stopped without a result. Read less: \
                 select fewer columns, or filter on a column that the data is sorted by."
            ));
        }
        Ok(Reply {
            summary,
            hints,
            warnings,
            blocks: Vec::new(),
        })
    }

    async fn query(&self, ctx: &SessionContext, statement: Statement) -> Result<Reply> {
        let Planned {
            frame,
            warnings,
            is_plan,
            limited,
        } = self.plan(ctx, statement).await?;
        let schema = frame.schema().as_arrow().clone();
        let batches = frame.collect().await?;
        let found: usize = batches.iter().map(|b| b.num_rows()).sum();

        let csv = to_csv(
            &schema,
            &batches,
            MAX_ROWS,
            if is_plan {
                MAX_PLAN_CHARS
            } else {
                MAX_CELL_CHARS
            },
            MAX_REPLY_CHARS - SUMMARY_CHARS - json_chars(&warnings),
        )?;

        let more_rows = found > MAX_ROWS;
        let mut summary = Map::new();
        summary.insert("returned_rows".into(), json!(csv.rows));
        summary.insert(
            "total_rows".into(),
            match more_rows && limited {
                true => json!(format!(">= {found}")),
                false => json!(found),
            },
        );
        summary.insert("truncated".into(), json!(csv.rows < found));
        let mut hints = Vec::new();
        if more_rows {
            hints.push(
                "There are more rows than shown. Use COUNT(*) for the total, and aggregate, \
                 filter, or page with ORDER BY and LIMIT/OFFSET instead of reading them all."
                    .to_string(),
            );
        }
        if csv.rows < found.min(MAX_ROWS) {
            hints.push(format!(
                "Only {} rows fit in the limit of {MAX_REPLY_CHARS} characters. Select fewer or \
                 shorter columns.",
                csv.rows
            ));
        }
        if csv.cut_cells > 0 {
            hints.push(format!(
                "{} cells were cut, marked …[+N chars]. Use length() and substr() for long text.",
                csv.cut_cells
            ));
        }
        if schema.fields().len() > WIDE_COLUMNS {
            hints.push(format!(
                "The result has {} columns. Select only the ones you need.",
                schema.fields().len()
            ));
        }
        Ok(Reply {
            summary,
            hints,
            warnings,
            blocks: vec![csv.text],
        })
    }

    fn find_table(&self, name: &str) -> Result<&TableInfo> {
        let parsed = TableReference::from(name);
        self.tables
            .iter()
            .find(|t| t.name == name || t.name == parsed.table())
            .ok_or_else(|| {
                let known = agent_error::Known {
                    tables: self.tables.iter().map(|t| t.name.clone()).collect(),
                    functions: Vec::new(),
                };
                AgentError::unknown_table(name, &known).into()
            })
    }
}

/// A statement planned as `query` runs it.
struct Planned {
    frame: DataFrame,
    /// For the tables it reads, and for how it reads them.
    warnings: Vec<String>,
    /// EXPLAIN: one long cell.
    is_plan: bool,
    /// Whether at most `MAX_ROWS + 1` rows are fetched.
    limited: bool,
}

/// An OFFSET over rows that are not sorted.
fn pages_in_no_order(plan: &LogicalPlan) -> bool {
    fn sorted(plan: &LogicalPlan) -> bool {
        match plan {
            LogicalPlan::Sort(_) => true,
            LogicalPlan::Projection(p) => sorted(&p.input),
            LogicalPlan::SubqueryAlias(a) => sorted(&a.input),
            LogicalPlan::Filter(f) => sorted(&f.input),
            LogicalPlan::Limit(l) => sorted(&l.input),
            _ => false,
        }
    }
    plan.exists(|node| {
        Ok(match node {
            LogicalPlan::Limit(limit) => {
                let skips = matches!(limit.get_skip_type(), Ok(SkipType::Literal(n)) if n > 0);
                skips && !sorted(&limit.input)
            }
            _ => false,
        })
    })
    .unwrap_or(false)
}

/// From file metadata, without reading the data.
async fn size_of(ctx: &SessionContext, table: &str) -> Result<Size> {
    let frame = ctx.table(TableReference::bare(table)).await?;
    let plan = frame.create_physical_plan().await?;
    // One file can be split over several partitions.
    let mut files = HashMap::new();
    collect_files(&plan, &mut files);
    let statistics = StatisticsContext::new().compute(plan.as_ref(), &StatisticsArgs::new())?;
    Ok(Size {
        files: files.len(),
        bytes: files.values().sum(),
        rows: statistics.num_rows,
    })
}

fn collect_files(plan: &Arc<dyn ExecutionPlan>, files: &mut HashMap<String, u64>) {
    let scan = plan
        .downcast_ref::<DataSourceExec>()
        .and_then(|source| source.data_source().downcast_ref::<FileScanConfig>());
    for file in scan
        .iter()
        .flat_map(|s| &s.file_groups)
        .flat_map(|g| g.iter())
    {
        files.insert(file.object_meta.location.to_string(), file.object_meta.size);
    }
    for child in plan.children() {
        collect_files(child, files);
    }
}

/// The name as given, or the only one that differs from it in case.
fn find_column(schema: &Schema, name: &str) -> Result<usize> {
    let name = name.trim_matches('"');
    if let Ok(i) = schema.index_of(name) {
        return Ok(i);
    }
    let similar: Vec<usize> = (0..schema.fields().len())
        .filter(|i| schema.field(*i).name().eq_ignore_ascii_case(name))
        .collect();
    match similar[..] {
        [i] => Ok(i),
        _ => {
            let names: Vec<&str> = schema.fields().iter().map(|f| f.name().as_str()).collect();
            Err(AgentError::unknown_column(name, &names).into())
        }
    }
}

fn rows_text(rows: &Precision<usize>) -> String {
    match rows {
        Precision::Exact(n) => n.to_string(),
        Precision::Inexact(n) => format!("~{n}"),
        Precision::Absent => String::new(),
    }
}

fn rows_json(rows: &Precision<usize>) -> Value {
    match rows {
        Precision::Exact(n) => json!(n),
        Precision::Inexact(_) => json!(rows_text(rows)),
        Precision::Absent => Value::Null,
    }
}

/// Characters these take in the summary, with escapes.
fn json_chars(warnings: &[String]) -> usize {
    json!(warnings).to_string().chars().count()
}

struct Reply {
    summary: Map<String, Value>,
    hints: Vec<String>,
    warnings: Vec<String>,
    blocks: Vec<String>,
}

impl Reply {
    /// The summary goes first: an agent should see `truncated` before the rows.
    fn into_blocks(self, stats: Value) -> Vec<String> {
        let mut summary = self.summary;
        if !self.hints.is_empty() {
            summary.insert("hint".into(), json!(self.hints.join(" ")));
        }
        if !self.warnings.is_empty() {
            summary.insert("warnings".into(), json!(self.warnings));
        }
        summary.insert("stats".into(), stats);
        let mut all = vec![Value::Object(summary).to_string()];
        all.extend(self.blocks);
        all
    }
}
