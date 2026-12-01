//! Whose findings one PR is measured on, and how that was chosen.

use crate::external::github::{Comment, PrView};
use crate::external::parse::{detect_reviewer, marked_among};
use crate::external::patterns::Patterns;

/// The reviewers one PR is read with.
pub struct Chosen {
    pub reviewers: Vec<String>,
    /// Those of them that post in fluence-review's format.
    pub marked: Vec<String>,
    /// How they were found; `None` when `--reviewer` named them.
    pub how: Option<&'static str>,
}

/// The reviewers `--reviewer` named, else the one [`detect_reviewer`] finds.
pub fn choose(
    p: &Patterns,
    named: Option<&Vec<String>>,
    pr: &PrView,
    comments: &[Comment],
) -> Result<Chosen, String> {
    if let Some(named) = named {
        return Ok(Chosen {
            reviewers: named.clone(),
            marked: marked_among(p, pr, comments, named),
            how: None,
        });
    }
    let (reviewers, marked) = detect_reviewer(p, pr, comments)?;
    let how = if marked {
        "fluence-review marks"
    } else {
        "default: every commenter but the PR author and bots"
    };
    let marked = if marked {
        reviewers.clone()
    } else {
        Vec::new()
    };
    Ok(Chosen {
        reviewers,
        marked,
        how: Some(how),
    })
}
