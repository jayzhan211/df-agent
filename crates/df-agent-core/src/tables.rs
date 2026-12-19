//! Turns the config into DataFusion tables.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use datafusion::arrow::csv::reader::Format as CsvFormat;
use datafusion::common::TableReference;
use datafusion::common::utils::quote_identifier;
use datafusion::prelude::{
    CsvReadOptions, DataFrame, JsonReadOptions, ParquetReadOptions, SessionContext,
};

use crate::config::{Config, Table, View};
use crate::{Error, Result};

/// What the agent is told about a table besides its schema and statistics.
#[derive(Debug, Clone)]
pub struct TableInfo {
    pub name: String,
    pub format: &'static str,
    /// As written in the config. Views have none.
    pub path: Option<PathBuf>,
    /// Things that make a naive query on this table quietly wrong.
    pub warnings: Vec<String>,
}

/// All warnings of one reply together.
const MAX_WARNINGS_CHARS: usize = 4_000;
const MAX_WARNING_CHARS: usize = 2_000;

const EXTENSIONS: [(&str, &str); 5] = [
    ("parquet", "parquet"),
    ("csv", "csv"),
    ("json", "json"),
    ("jsonl", "json"),
    ("ndjson", "json"),
];

pub async fn register_all(
    ctx: &SessionContext,
    config: &Config,
    base: &Path,
) -> Result<Vec<TableInfo>> {
    let mut names = HashSet::new();
    let all_names = config.tables.iter().map(|t| &t.name);
    for name in all_names.chain(config.views.iter().map(|v| &v.name)) {
        if !names.insert(name) {
            return Err(Error::Other(format!(
                "the config defines {name} more than once"
            )));
        }
    }

    let mut infos = Vec::new();
    for table in &config.tables {
        let info = register_table(ctx, table, base)
            .await
            .map_err(|e| Error::Other(format!("table {}: {e}", table.name)))?;
        infos.push(info);
    }
    for view in &config.views {
        let info = register_view(ctx, view, &infos)
            .await
            .map_err(|e| Error::Other(format!("view {}: {e}", view.name)))?;
        infos.push(info);
    }
    // A view keeps its own reference to the tables it reads.
    for table in config.tables.iter().filter(|t| t.hidden) {
        ctx.deregister_table(TableReference::bare(table.name.as_str()))?;
        infos.retain(|info| info.name != table.name);
    }
    Ok(infos)
}

async fn register_table(ctx: &SessionContext, table: &Table, base: &Path) -> Result<TableInfo> {
    let path = base.join(&table.path);
    let path = path
        .canonicalize()
        .map_err(|e| Error::Other(format!("{}: {e}", path.display())))?;
    let (extension, format) = detect_format(&path)?;
    if table.binary_as_string && format != "parquet" {
        return Err(Error::Other("binary_as_string is for Parquet only".into()));
    }
    let location = location(&path)?;
    let name = TableReference::bare(table.name.as_str());

    let mut warnings = Vec::new();
    match format {
        "parquet" if table.binary_as_string => {
            let sql = format!(
                "CREATE EXTERNAL TABLE {} STORED AS PARQUET LOCATION '{}' \
                 OPTIONS ('format.binary_as_string' 'true')",
                quote_identifier(&table.name),
                location.replace('\'', "''"),
            );
            ctx.sql(&sql).await?.collect().await?;
        }
        "parquet" => {
            ctx.register_parquet(name, location, ParquetReadOptions::default())
                .await?;
        }
        "csv" => warnings = register_csv(ctx, name, &path, &location).await?,
        _ => {
            let extension = format!(".{extension}");
            let options = JsonReadOptions::default().file_extension(&extension);
            ctx.register_json(name, location, options).await?;
        }
    }
    Ok(TableInfo {
        name: table.name.clone(),
        format,
        path: Some(table.path.clone()),
        warnings,
    })
}

async fn register_view(
    ctx: &SessionContext,
    view: &View,
    known: &[TableInfo],
) -> Result<TableInfo> {
    let state = ctx.state();
    let dialect = state.config().options().sql_parser.dialect;
    let statement = state.sql_to_statement(&view.sql, &dialect)?;
    let uses = state.resolve_table_references(&statement)?;
    let sql = format!(
        "CREATE VIEW {} AS {}",
        quote_identifier(&view.name),
        view.sql
    );
    ctx.sql(&sql).await?.collect().await?;
    Ok(TableInfo {
        name: view.name.clone(),
        format: "view",
        path: None,
        warnings: warnings_for(known, &uses),
    })
}

/// The warnings of every table in `uses`.
pub fn warnings_for(infos: &[TableInfo], uses: &[TableReference]) -> Vec<String> {
    let used = |info: &&TableInfo| uses.iter().any(|used| used.table() == info.name);
    limited(infos.iter().filter(used).flat_map(|info| &info.warnings))
}

/// Whole warnings up to [`MAX_WARNINGS_CHARS`], each told once.
pub fn limited<'a>(warnings: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let (mut chars, mut dropped) = (0, 0);
    for warning in warnings {
        if kept.contains(warning) {
            continue;
        }
        chars += warning.chars().count();
        if chars > MAX_WARNINGS_CHARS {
            dropped += 1;
        } else {
            kept.push(warning.clone());
        }
    }
    if dropped > 0 {
        kept.push(format!(
            "{dropped} more tables have warnings. See describe_table."
        ));
    }
    kept
}

/// (extension, format) of a file, or of the files in a folder.
fn detect_format(path: &Path) -> Result<(&'static str, &'static str)> {
    let known = |file: &Path| {
        let extension = file.extension()?.to_str()?;
        EXTENSIONS.iter().find(|(e, _)| *e == extension).copied()
    };
    let mut found: Vec<_> = if path.is_dir() {
        files_in(path)?.iter().filter_map(|f| known(f)).collect()
    } else {
        known(path).into_iter().collect()
    };
    found.sort();
    found.dedup();
    match found[..] {
        [one] => Ok(one),
        [] => Err(Error::Other(format!(
            "{}: no .parquet, .csv, .json, .jsonl or .ndjson file",
            path.display()
        ))),
        _ => Err(Error::Other(format!(
            "{}: files of different types; use one table per type, each in its own folder",
            path.display()
        ))),
    }
}

/// The files directly in `dir`, sorted, without hidden ones.
fn files_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() && !file_name(&path).starts_with('.') {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// DataFusion takes a path with a trailing slash as a folder.
fn location(path: &Path) -> Result<String> {
    let text = path
        .to_str()
        .ok_or_else(|| Error::Other(format!("{}: not valid UTF-8", path.display())))?;
    Ok(match path.is_dir() {
        true => format!("{text}/"),
        false => text.to_string(),
    })
}

/// DataFusion reads the CSV files of one table by position, so a folder whose
/// files do not all have the same columns fails or mixes columns up. Read each
/// set of columns on its own and match them by name.
async fn register_csv(
    ctx: &SessionContext,
    name: TableReference,
    path: &Path,
    location: &str,
) -> Result<Vec<String>> {
    let mut by_header: Vec<(Vec<String>, Vec<PathBuf>)> = Vec::new();
    if path.is_dir() {
        for file in files_in(path)? {
            if file.extension().is_none_or(|e| e != "csv") {
                continue;
            }
            let header = csv_header(&file)?;
            if header.is_empty() {
                continue;
            }
            match by_header.iter_mut().find(|(h, _)| *h == header) {
                Some((_, files)) => files.push(file),
                None => by_header.push((header, vec![file])),
            }
        }
    }
    if by_header.len() < 2 {
        ctx.register_csv(name, location, CsvReadOptions::default())
            .await?;
        return Ok(Vec::new());
    }

    let mut all: Option<DataFrame> = None;
    for (_, files) in &by_header {
        let files = files
            .iter()
            .map(|f| self::location(f))
            .collect::<Result<Vec<_>>>()?;
        let part = ctx.read_csv(files, CsvReadOptions::default()).await?;
        all = Some(match all {
            Some(all) => all.union_by_name(part)?,
            None => part,
        });
    }
    let warning = drift_warning(name.table(), &by_header);
    ctx.register_table(name, all.expect("two or more headers").into_view())?;
    Ok(warning.into_iter().collect())
}

fn csv_header(file: &Path) -> Result<Vec<String>> {
    let (schema, _) = CsvFormat::default()
        .with_header(true)
        .infer_schema(std::fs::File::open(file)?, Some(0))
        .map_err(|e| Error::Other(format!("{}: {e}", file.display())))?;
    Ok(schema.fields().iter().map(|f| f.name().clone()).collect())
}

/// None if the files only differ in the order of their columns.
fn drift_warning(table: &str, by_header: &[(Vec<String>, Vec<PathBuf>)]) -> Option<String> {
    const MAX_LISTED: usize = 10;
    let mut files: Vec<String> = by_header
        .iter()
        .flat_map(|(_, files)| files.iter().map(|f| file_name(f)))
        .collect();
    files.sort();

    // Columns that are missing from the same files are told together.
    let mut partial: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    let mut seen = HashSet::new();
    for column in by_header.iter().flat_map(|(header, _)| header) {
        if !seen.insert(column) {
            continue;
        }
        let mut has: Vec<String> = by_header
            .iter()
            .filter(|(header, _)| header.contains(column))
            .flat_map(|(_, files)| files.iter().map(|f| file_name(f)))
            .collect();
        has.sort();
        if has.len() == files.len() {
            continue;
        }
        let column = quote_identifier(column).into_owned();
        match partial.iter_mut().find(|(_, files)| *files == has) {
            Some((columns, _)) => columns.push(column),
            None => partial.push((vec![column], has)),
        }
    }
    if partial.is_empty() {
        return None;
    }
    let listed = |items: &[String]| match items.len() {
        n if n > MAX_LISTED => format!(
            "{} and {} more",
            items[..MAX_LISTED].join(", "),
            n - MAX_LISTED
        ),
        _ => items.join(", "),
    };
    let mut parts: Vec<String> = partial
        .iter()
        .take(MAX_LISTED)
        .map(|(columns, has)| {
            format!(
                "{} only in {} of {} files ({})",
                listed(columns),
                has.len(),
                files.len(),
                listed(has)
            )
        })
        .collect();
    if partial.len() > MAX_LISTED {
        parts.push(format!("{} more groups", partial.len() - MAX_LISTED));
    }
    let warning = format!(
        "The files of {} do not all have the same columns: {}. Columns are matched by name and \
         are NULL for rows from files without them, so an aggregate over one of these columns \
         skips the other files. If a column was renamed between files, combine the old and the \
         new name with COALESCE.",
        quote_identifier(table),
        parts.join("; ")
    );
    Some(crate::output::cut(warning, MAX_WARNING_CHARS - 50).0)
}
