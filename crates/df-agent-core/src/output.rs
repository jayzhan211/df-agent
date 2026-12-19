//! Results as CSV that fits in an agent's context.

use std::fmt::Write;

use datafusion::arrow::array::{Array, RecordBatch};
use datafusion::arrow::datatypes::Schema;
use datafusion::arrow::util::display::{ArrayFormatter, FormatOptions};

use crate::Result;

pub struct Csv {
    pub text: String,
    /// Rows written, without the header.
    pub rows: usize,
    /// Cells that were cut at the length limit.
    pub cut_cells: usize,
}

/// Write whole rows until `max_rows` or `max_chars` is reached. Longer cells
/// keep their first `max_cell` characters. NULL is empty, an empty string `""`.
pub fn to_csv(
    schema: &Schema,
    batches: &[RecordBatch],
    max_rows: usize,
    max_cell: usize,
    max_chars: usize,
) -> Result<Csv> {
    let header: Vec<_> = schema.fields().iter().map(|f| escape(f.name())).collect();
    let mut csv = Csv {
        text: header.join(",") + "\n",
        rows: 0,
        cut_cells: 0,
    };
    let mut chars = csv.text.chars().count();
    if chars > max_chars {
        csv.text.clear();
        return Ok(csv);
    }

    let options = FormatOptions::default().with_display_error(true);
    for batch in batches {
        // logical_nulls: an untyped NULL has no validity bitmap.
        let columns = batch
            .columns()
            .iter()
            .map(|column| {
                let values = ArrayFormatter::try_new(column, &options)?;
                Ok((values, column.logical_nulls()))
            })
            .collect::<Result<Vec<_>>>()?;
        for row in 0..batch.num_rows() {
            let mut line = String::new();
            let mut cut_cells = 0;
            for (i, (values, nulls)) in columns.iter().enumerate() {
                if i > 0 {
                    line.push(',');
                }
                if nulls.as_ref().is_none_or(|nulls| nulls.is_valid(row)) {
                    let (value, cut) = cut(values.value(row).to_string(), max_cell);
                    cut_cells += usize::from(cut);
                    line.push_str(&escape(&value));
                }
            }
            line.push('\n');
            chars += line.chars().count();
            if csv.rows == max_rows || chars > max_chars {
                return Ok(csv);
            }
            csv.text.push_str(&line);
            csv.rows += 1;
            csv.cut_cells += cut_cells;
        }
    }
    Ok(csv)
}

/// The first `max` characters with a note about the rest, and whether there
/// was more.
pub fn cut(mut text: String, max: usize) -> (String, bool) {
    let Some((end, _)) = text.char_indices().nth(max) else {
        return (text, false);
    };
    let left_out = text[end..].chars().count();
    text.truncate(end);
    let _ = write!(text, "…[+{left_out} chars]");
    (text, true)
}

pub fn escape(value: &str) -> String {
    if value.is_empty() || value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}
