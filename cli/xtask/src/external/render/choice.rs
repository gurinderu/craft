//! The line that says which reviewer and format a PR was read with.

use crate::external::pr::PrMatch;

/// Which reviewer and format were chosen and what they yielded, so a zero is never silent; `None` when the reviewer
/// was named (`how` `None`) and findings were found.
pub fn choice_line(p: &PrMatch, how: Option<&str>) -> Option<String> {
    let n = p.results.len();
    if how.is_none() && n > 0 && p.pre_existing == 0 {
        return None;
    }
    let who = if p.reviewers.is_empty() {
        "none found".to_owned()
    } else {
        p.reviewers.join(",")
    };
    let sev = p.results.iter().filter(|r| r.finding.sev.is_some()).count();
    let aside = if p.pre_existing > 0 {
        format!(", {} pre-existing set aside", p.pre_existing)
    } else {
        String::new()
    };
    Some(format!(
        "{}reviewer: {who} ({}), format {}: {n} finding(s) parsed, {sev} with a severity{aside}",
        if n > 0 { "" } else { "WARNING: " },
        how.unwrap_or("--reviewer"),
        format_of(p),
    ))
}

/// The format the reviewers' posts were read in: fluence-review's, generic, or each reviewer's own.
fn format_of(p: &PrMatch) -> String {
    if p.marked.is_empty() {
        "generic".to_owned()
    } else if p.marked == p.reviewers {
        "fluence-review".to_owned()
    } else {
        format!(
            "fluence-review for {}, generic for the rest",
            p.marked.join(",")
        )
    }
}
