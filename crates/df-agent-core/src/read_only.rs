//! Only statements that read are run.

use datafusion::execution::context::SQLOptions;
use datafusion::logical_expr::LogicalPlan;
use datafusion::sql::parser::{DFParser, Statement};
use datafusion::sql::sqlparser::ast::{Query, SetExpr, Statement as SqlStatement};

use crate::{AgentError, Error, Result};

/// Parse one statement, and refuse it if it is not one that reads.
///
/// [`check_plan`] is the actual guard. This one comes first because DataFusion
/// cannot plan every write statement (GRANT, MERGE, ...), and the agent should
/// get the same clear answer for those.
pub fn parse(sql: &str) -> Result<Statement> {
    let mut statements = DFParser::parse_sql(sql)?;
    if !statements.iter().all(reads_only) {
        return Err(Error::ReadOnly);
    }
    match (statements.pop_front(), statements.len()) {
        (Some(statement), 0) => Ok(statement),
        (None, _) => Err(AgentError::bad_request("There is no SQL statement to run.").into()),
        _ => Err(AgentError::bad_request("Send one SQL statement per call.").into()),
    }
}

pub fn check_plan(plan: &LogicalPlan) -> Result<()> {
    SQLOptions::new()
        .with_allow_ddl(false)
        .with_allow_dml(false)
        .with_allow_statements(false)
        .verify_plan(plan)
        .map_err(|_| Error::ReadOnly)
}

fn reads_only(statement: &Statement) -> bool {
    match statement {
        Statement::Statement(sql) => sql_reads_only(sql),
        Statement::Explain(explain) => reads_only(&explain.statement),
        _ => false,
    }
}

fn sql_reads_only(statement: &SqlStatement) -> bool {
    match statement {
        SqlStatement::Query(query) => query_reads_only(query),
        SqlStatement::Explain { statement, .. } => sql_reads_only(statement),
        SqlStatement::ExplainTable { .. }
        | SqlStatement::ShowTables { .. }
        | SqlStatement::ShowColumns { .. }
        | SqlStatement::ShowCreate { .. }
        | SqlStatement::ShowFunctions { .. }
        | SqlStatement::ShowVariable { .. }
        | SqlStatement::ShowVariables { .. }
        | SqlStatement::ShowViews { .. }
        | SqlStatement::ShowSchemas { .. }
        | SqlStatement::ShowDatabases { .. }
        | SqlStatement::ShowCatalogs { .. } => true,
        _ => false,
    }
}

fn query_reads_only(query: &Query) -> bool {
    let ctes = query.with.iter().flat_map(|with| &with.cte_tables);
    body_reads_only(&query.body) && ctes.into_iter().all(|cte| query_reads_only(&cte.query))
}

fn body_reads_only(body: &SetExpr) -> bool {
    match body {
        SetExpr::Select(select) => select.into.is_none(),
        SetExpr::Query(query) => query_reads_only(query),
        SetExpr::SetOperation { left, right, .. } => {
            body_reads_only(left) && body_reads_only(right)
        }
        SetExpr::Values(_) | SetExpr::Table(_) => true,
        SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Delete(_) | SetExpr::Merge(_) => false,
    }
}
