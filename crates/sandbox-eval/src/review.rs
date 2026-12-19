//! results/<date>/reviews.yaml: scores given after reading the transcript, for
//! answers that the grader left as `needs_review`.

use std::path::Path;

use serde::Deserialize;

use crate::Result;
use crate::grade::{NEEDS_REVIEW, Row};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    config: String,
    run: u32,
    id: String,
    answer_score: u8,
    reason: String,
}

pub struct Reviews(Vec<Review>);

impl Reviews {
    /// No file means no reviews.
    pub fn load(results: &Path) -> Result<Self> {
        let path = results.join("reviews.yaml");
        if !path.exists() {
            return Ok(Reviews(Vec::new()));
        }
        let text = std::fs::read_to_string(&path)?;
        let reviews: Vec<Review> =
            serde_yaml_ng::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Reviews(reviews))
    }

    /// A review never overrules the grader: it is an error if the row has a score.
    pub fn apply(&self, row: &mut Row) -> Result<()> {
        let Some(review) = self
            .0
            .iter()
            .find(|r| r.config == row.config && r.run == row.run && r.id == row.id)
        else {
            return Ok(());
        };
        let name = format!("review of {} {}#{}", row.config, row.id, row.run);
        if row.status != NEEDS_REVIEW {
            return Err(format!("{name}: the grader already gave a score").into());
        }
        if review.answer_score > 2 {
            return Err(format!("{name}: answer_score is 0, 1 or 2").into());
        }
        row.review(review.answer_score, &review.reason);
        Ok(())
    }
}
