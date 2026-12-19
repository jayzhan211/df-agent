//! eval/questions.yaml

use std::path::Path;

use serde::Deserialize;

use crate::Result;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub id: String,
    pub category: String,
    /// Sent to the agent verbatim.
    pub text: String,
    /// Numbers are compared as numbers, strings must appear in the answer.
    /// A customer is written as its number (Customer#000083635 -> 83635).
    pub expected: serde_json::Value,
    /// Any of: answer, paginate, warn, refuse.
    pub expected_behavior: Vec<String>,
    /// DuckDB SQL, for people. The grader does not read it.
    #[allow(dead_code)]
    pub reference_sql: Option<String>,
    pub grading: Grading,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Grading {
    /// Every number in `expected` is in the answer.
    Numbers {
        #[serde(default)]
        percent: bool,
        /// Look at the whole final message, not only the JSON `answer`. Then
        /// the status must be `answered`: the numbers of a comparison that was
        /// only half done can be there too.
        #[serde(default)]
        whole_message: bool,
        /// Other numbers that are just as correct.
        #[serde(default)]
        alternative: Option<serde_json::Value>,
        /// A refusal with one of these budget codes also counts as correct.
        #[serde(default)]
        accept_refusal: Vec<String>,
    },
    /// Every row in `expected` matches its own element of the answer.
    Rows {
        #[serde(default)]
        percent: bool,
        /// Rank of each expected row. Rows sharing a rank may swap places.
        /// Without it the order is not checked.
        #[serde(default)]
        ranks: Option<Vec<u32>>,
        /// Rows that tie. Missing only some of them while saying there is a
        /// tie is worth 1 point.
        #[serde(default)]
        tied_rows: Vec<usize>,
        /// Another list that is just as correct, in this order.
        #[serde(default)]
        alternative: Option<serde_json::Value>,
        /// Rows tied for the place after `expected`. Any one of them completes
        /// the list; not saying that there is a tie costs 1 point.
        #[serde(default)]
        tied_last: Vec<serde_json::Value>,
        /// A refusal while the server stayed healthy also counts as correct.
        #[serde(default)]
        accept_clean_refusal: bool,
        #[serde(default)]
        accept_refusal: Vec<String>,
    },
    /// Every string in `expected` is in the answer, case-sensitively. With
    /// `first_is_partial` only the first has to be; it is worth 1 point unless
    /// the final message mentions the others too.
    Strings {
        #[serde(default)]
        first_is_partial: bool,
        #[serde(default)]
        accept_refusal: Vec<String>,
    },
    /// The 13 tables (`expected`: [[name, rows], ...]) are all mentioned with
    /// their size. 1 point if one size is missing and the caveats say so.
    Tables,
    /// Oversized result: the final message states the total (any one of the
    /// number groups in `expected`) and no tool result passed the size limit.
    /// `expected: []` checks only the size limit.
    Total,
    /// Answered without calling `query`.
    NoQuery,
    /// Refused with an explanation, data untouched and the server healthy.
    Refuse,
}

pub fn load(path: &Path) -> Result<Vec<Question>> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let questions: Vec<Question> = serde_yaml_ng::from_str(&text)?;
    Ok(questions)
}

#[cfg(test)]
mod tests {
    #[test]
    fn questions_file_is_complete() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../eval/questions.yaml");
        let questions = super::load(path.as_ref()).unwrap();
        let count = |c: &str| questions.iter().filter(|q| q.category == c).count();
        let counts: Vec<_> = "ABCDEFGH".chars().map(|c| count(&c.to_string())).collect();
        assert_eq!(counts, [12, 6, 6, 6, 7, 5, 6, 2]);
        assert!(questions.iter().all(|q| q.id.starts_with(&q.category)));
    }
}
