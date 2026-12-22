//! Errors as the agent gets them: JSON with a `code` to act on, the message, and
//! what to do about it. DataFusion's own text gives advice that an agent cannot
//! follow here (change a setting) and suggestions that mislead (`date_bin` for
//! `date_diff`), so the messages are rewritten.

use datafusion::arrow::error::ArrowError;
use datafusion::common::utils::datafusion_strsim::{levenshtein, normalized_levenshtein};
use datafusion::common::utils::quote_identifier;
use datafusion::common::{Column, SchemaError};
use datafusion::error::DataFusionError;
use datafusion::sql::sqlparser::parser::ParserError;
use serde_json::{Map, Value, json};

use crate::output::cut;

const MAX_MESSAGE_CHARS: usize = 600;
const MAX_LIST_CHARS: usize = 1_500;
const MAX_SUGGESTIONS: usize = 3;

/// Displayed as the JSON that the agent gets.
#[derive(Debug)]
pub struct AgentError {
    pub code: &'static str,
    pub message: String,
    /// Names as they must be written in SQL.
    pub did_you_mean: Vec<String>,
    pub hint: Option<String>,
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut error = Map::new();
        error.insert("code".into(), json!(self.code));
        error.insert("message".into(), json!(self.message));
        if !self.did_you_mean.is_empty() {
            error.insert("did_you_mean".into(), json!(self.did_you_mean));
        }
        if let Some(hint) = &self.hint {
            error.insert("hint".into(), json!(hint));
        }
        write!(f, "{}", json!({"error": Value::Object(error)}))
    }
}

impl AgentError {
    pub fn new(code: &'static str, message: impl Into<String>, hint: Option<&str>) -> Self {
        AgentError {
            code,
            message: cut(message.into(), MAX_MESSAGE_CHARS).0,
            did_you_mean: Vec::new(),
            hint: hint.map(str::to_string),
        }
    }

    fn with_hint(mut self, hint: String) -> Self {
        self.hint = Some(hint);
        self
    }

    fn with_suggestions(mut self, names: Vec<String>) -> Self {
        self.did_you_mean = names;
        self
    }

    pub fn read_only() -> Self {
        Self::new(
            "READ_ONLY",
            "This server only reads data. The statement was not run and nothing was changed.",
            Some(
                "Only SELECT, SHOW, DESCRIBE and EXPLAIN work. There is no way to write, export, \
                 change or delete files or tables here, so tell the user that.",
            ),
        )
    }

    pub fn unknown_table(name: &str, known: &Known) -> Self {
        let similar = similar(name, known.tables.iter().map(|t| (t.as_str(), quote(t))));
        let tables: Vec<String> = known.tables.iter().map(|t| quote(t)).collect();
        let hint = format!(
            "Tables: {}. Files can only be read through these tables.",
            list(&tables)
        );
        Self::new("UNKNOWN_TABLE", format!("There is no table {name}."), None)
            .with_suggestions(similar)
            .with_hint(hint)
    }

    /// `columns` as they are named in the table.
    pub fn unknown_column(name: &str, columns: &[&str]) -> Self {
        let similar = similar(name, columns.iter().map(|c| (*c, quote(c))));
        let quoted: Vec<String> = columns.iter().map(|c| quote(c)).collect();
        Self::new(
            "UNKNOWN_COLUMN",
            format!("There is no column {name}."),
            None,
        )
        .with_suggestions(similar)
        .with_hint(column_hint(&quoted))
    }

    pub fn bad_request(message: &str) -> Self {
        Self::new("BAD_REQUEST", message, None)
    }

    /// For an error that DataFusion gave. `known` is what the session has.
    pub fn from_datafusion(error: &DataFusionError, known: &Known) -> Self {
        let message = chain(error);
        match root(error) {
            DataFusionError::SQL(parser, _) => Self::new(
                "SQL_SYNTAX",
                parser_message(parser),
                Some(
                    "The SQL could not be parsed at the place given. DataFusion's SQL is close \
                     to PostgreSQL's: names in double quotes, text in single quotes.",
                ),
            ),
            DataFusionError::SchemaError(schema, _) => match schema.as_ref() {
                SchemaError::FieldNotFound {
                    field,
                    valid_fields,
                } => no_field(field, valid_fields),
                SchemaError::AmbiguousReference { field } => Self::new(
                    "AMBIGUOUS_COLUMN",
                    format!(
                        "More than one table in the query has a column {}.",
                        field.name()
                    ),
                    Some(
                        "Write the column with the name or alias of its table in front, like \
                         t.name.",
                    ),
                ),
                other => Self::new("PLAN_ERROR", other.to_string(), None),
            },
            DataFusionError::Plan(text) => plan_error(text, &message, known),
            DataFusionError::NotImplemented(_) => Self::new(
                "NOT_SUPPORTED",
                message,
                Some("DataFusion cannot run this yet. Write the query in another way."),
            ),
            DataFusionError::Internal(_) => Self::internal(message),
            DataFusionError::ArrowError(arrow, _) => match arrow.as_ref() {
                ArrowError::CastError(_) | ArrowError::ParseError(_) => {
                    Self::new("TYPE_MISMATCH", message, Some(CAST_HINT))
                }
                ArrowError::DivideByZero => Self::new(
                    "EXECUTION_ERROR",
                    message,
                    Some("Divide by NULLIF(divisor, 0) to get NULL instead."),
                ),
                _ => Self::new("EXECUTION_ERROR", message, None),
            },
            DataFusionError::Configuration(_) => Self::new("BAD_REQUEST", message, None),
            _ => Self::new("EXECUTION_ERROR", message, None),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(
            "INTERNAL",
            message,
            Some(
                "This is a bug in DataFusion or in this server, not a mistake in the query. Write \
                 the query in another way.",
            ),
        )
    }
}

/// What the session has, to suggest names from.
#[derive(Debug, Default)]
pub struct Known {
    pub tables: Vec<String>,
    pub functions: Vec<String>,
}

const CAST_HINT: &str = "A value could not be turned into another type. Compare and combine \
     values of the same type (describe_table shows the types), CAST explicitly, or use TRY_CAST, \
     which gives NULL for values that cannot be converted.";

/// Functions of other databases that DataFusion does not have, and what to use.
const INSTEAD: [(&[&str], &str); 2] = [
    (
        &["date_diff", "datediff", "timestampdiff", "timestamp_diff"],
        "Subtract instead: b - a is an interval for timestamps and a number of days for dates. \
         date_part('epoch', b - a) gives the seconds between two timestamps.",
    ),
    (
        &["unix_timestamp", "epoch", "epoch_ms", "to_unix_timestamp"],
        "to_unixtime(t) or date_part('epoch', t) gives the seconds since 1970-01-01.",
    ),
];

fn plan_error(text: &str, message: &str, known: &Known) -> AgentError {
    if let Some(name) = between(text, "table '", "' not found") {
        let name = name.strip_prefix("datafusion.public.").unwrap_or(name);
        return AgentError::unknown_table(name, known);
    }
    if let Some(name) = between(text, "Invalid function '", "'") {
        return unknown_function(name, known);
    }
    const TYPES: [&str; 5] = [
        "Cannot coerce",
        "There isn't a common type",
        "Cannot infer common",
        "Cannot automatically convert",
        "Unsupported CAST",
    ];
    if TYPES.iter().any(|t| text.contains(t)) {
        return AgentError::new("TYPE_MISMATCH", message, Some(CAST_HINT));
    }
    const ARGUMENTS: [&str; 3] = [
        "failed to match any signature",
        "No function matches the given name and argument types",
        "does not support zero arguments",
    ];
    if ARGUMENTS.iter().any(|a| text.contains(a)) {
        // The last sentence says it best, and the list before it can be long.
        let short = match between(
            text,
            "No function matches the given name and argument types '",
            "'",
        ) {
            Some(call) => format!("No function matches the arguments of {call}."),
            None => message.to_string(),
        };
        let function = between(text, "Function '", "'").or_else(|| between(text, "'", "'"));
        let hint = match function {
            Some(f) => format!(
                "{f} does not take arguments of these types, or this many. SHOW FUNCTIONS LIKE \
                 '{f}' lists what it takes; CAST the arguments to those types."
            ),
            None => "CAST the arguments to the types that the function takes.".into(),
        };
        return AgentError::new("BAD_ARGUMENTS", short, None).with_hint(hint);
    }
    AgentError::new("PLAN_ERROR", message, None)
}

fn unknown_function(name: &str, known: &Known) -> AgentError {
    let lower = name.to_lowercase();
    let error = AgentError::new(
        "UNKNOWN_FUNCTION",
        format!("There is no function {name}."),
        None,
    );
    if let Some((_, instead)) = INSTEAD
        .iter()
        .find(|(names, _)| names.contains(&lower.as_str()))
    {
        return error.with_hint(instead.to_string());
    }
    // Only names a typo away: DataFusion's own guess is often another function.
    let mut close: Vec<(usize, &String)> = known
        .functions
        .iter()
        .map(|f| (levenshtein(&lower, &f.to_lowercase()), f))
        .filter(|(distance, _)| *distance <= 2 && *distance * 3 <= lower.len())
        .collect();
    close.sort();
    close.dedup_by(|a, b| a.1 == b.1);
    let close = close
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, f)| f.clone());
    let word = lower.split('_').max_by_key(|w| w.len()).unwrap_or(&lower);
    error.with_suggestions(close.collect()).with_hint(format!(
        "SHOW FUNCTIONS LIKE '%{word}%' lists the functions with {word} in their name."
    ))
}

fn no_field(field: &Column, valid_fields: &[Column]) -> AgentError {
    let written = |c: &Column| match (&field.relation, &c.relation) {
        (Some(_), Some(table)) => format!("{}.{}", table.to_quoted_string(), quote(&c.name)),
        _ => quote(&c.name),
    };
    let similar = similar(
        &field.name,
        valid_fields.iter().map(|c| (c.name.as_str(), written(c))),
    );
    let mut names: Vec<String> = valid_fields.iter().map(written).collect();
    names.dedup();
    AgentError::new(
        "UNKNOWN_COLUMN",
        format!("There is no column {}.", field.flat_name()),
        None,
    )
    .with_suggestions(similar)
    .with_hint(column_hint(&names))
}

fn column_hint(columns: &[String]) -> String {
    format!(
        "Names are case sensitive, and names with capital letters must be in double quotes. \
         Columns: {}.",
        list(columns)
    )
}

/// `(name, as written in SQL)` that differ only in case from `name`, or else are
/// close to it.
fn similar<'a>(name: &str, candidates: impl Iterator<Item = (&'a str, String)>) -> Vec<String> {
    let name = name.trim_matches('"').to_lowercase();
    let mut scored: Vec<(f64, String)> = candidates
        .filter_map(|(candidate, written)| {
            let candidate = candidate.to_lowercase();
            let score = match candidate == name {
                true => 2.0,
                false => normalized_levenshtein(&candidate, &name),
            };
            (score >= 0.6).then_some((score, written))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    if scored.first().is_some_and(|(score, _)| *score > 1.0) {
        scored.retain(|(score, _)| *score > 1.0);
    }
    let mut names: Vec<String> = scored.into_iter().map(|(_, n)| n).collect();
    names.dedup();
    names.truncate(MAX_SUGGESTIONS);
    names
}

/// Comma separated, within [`MAX_LIST_CHARS`].
fn list(names: &[String]) -> String {
    let mut text = String::new();
    for (i, name) in names.iter().enumerate() {
        if text.chars().count() + name.chars().count() > MAX_LIST_CHARS {
            text += &format!(" … and {} more", names.len() - i);
            break;
        }
        if i > 0 {
            text += ", ";
        }
        text += name;
    }
    text
}

fn quote(name: &str) -> String {
    quote_identifier(name).into_owned()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &text[text.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

/// The error that started it all.
fn root(error: &DataFusionError) -> &DataFusionError {
    let mut error = error.find_root();
    loop {
        error = match error {
            DataFusionError::Collection(errors) if !errors.is_empty() => errors[0].find_root(),
            DataFusionError::Shared(inner) => inner.find_root(),
            DataFusionError::Diagnostic(_, inner) => inner.find_root(),
            _ => return error,
        }
    }
}

/// The context that DataFusion added, then the message of the root, without the
/// names of internals ("type_coercion", "Optimizer rule ... failed").
fn chain(error: &DataFusionError) -> String {
    let mut parts = Vec::new();
    let mut error = error;
    loop {
        error = match error {
            DataFusionError::Context(context, inner) => {
                let internal = context == "type_coercion" || context.starts_with("Optimizer rule");
                if !internal {
                    parts.push(context.clone());
                }
                inner
            }
            DataFusionError::Diagnostic(_, inner) => inner,
            DataFusionError::Shared(inner) => inner,
            DataFusionError::Collection(errors) if !errors.is_empty() => &errors[0],
            DataFusionError::SQL(parser, _) => {
                parts.push(parser_message(parser));
                break;
            }
            DataFusionError::Internal(text) => {
                parts.push(text.clone());
                break;
            }
            DataFusionError::ArrowError(arrow, _) => {
                parts.push(arrow.to_string());
                break;
            }
            other => {
                parts.push(other.message().into_owned());
                break;
            }
        }
    }
    parts.join(": ")
}

fn parser_message(error: &ParserError) -> String {
    match error {
        ParserError::ParserError(text) | ParserError::TokenizerError(text) => text.clone(),
        other => other.to_string(),
    }
}
