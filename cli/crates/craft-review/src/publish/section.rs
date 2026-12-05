//! What the report says of publishing on the PR: the doubtful findings, numbered as the run record
//! keeps them (`doubtfulSection` in `finding-sort.mjs`, the JavaScript the binary replaced), and what came of posting the defects.

use serde_json::Value;

use super::sort::{line, text};
use super::{Posted, RunState};
use crate::plain::plain;

/// The heading of the doubtful findings in the report.
const DOUBTFUL_HEADING: &str = "## Doubtful — for the reviewer, not posted";

/// The report's sections: the doubtful findings and what was posted, '' when not asked.
pub(crate) fn section(run: &RunState) -> String {
    let Some(s) = &run.publish.sorting else {
        return String::new();
    };
    let doubtful = doubtful_section(&s.doubtful, &s.note);
    let posted = match &run.publish.posted {
        None => format!("- {} defect(s) to post; not posted yet", s.defects.len()),
        Some(p) => posted_line(p),
    };
    // Where the defects were placed hangs on the changed lines: one that could not be read is said
    // beside what was posted, not only among the doubtful findings.
    let posted = if s.note.is_empty() {
        posted
    } else {
        format!("{posted}\n- ⚠️ {}", plain(&s.note))
    };
    format!("{doubtful}\n\n## PR comments\n{posted}\n")
}

/// One line of what came of posting, what gh said plain ([`plain`]).
pub(super) fn posted_line(p: &Posted) -> String {
    let (reason, error) = (plain(&p.reason), plain(&p.error));
    let no_file = if p.no_file == 0 {
        String::new()
    } else {
        format!(
            " · {} defect(s) name no file and could not be posted",
            p.no_file
        )
    };
    if p.requested == 0 {
        return format!("- {reason}{no_file}");
    }
    if p.posted + p.already + p.failed == 0 {
        return format!(
            "- ⚠️ nothing was posted ({} defect(s)): {reason}{no_file}",
            p.requested
        );
    }
    let warn = if p.error.is_empty() && p.posted + p.already == p.requested {
        ""
    } else {
        "⚠️ "
    };
    let failed = if error.is_empty() {
        String::new()
    } else {
        format!(" · gh failed: {error}")
    };
    let to_file = if p.to_file == 0 {
        String::new()
    } else {
        format!(
            " · {} posted on its file, GitHub refusing its line as outside the PR's diff",
            p.to_file
        )
    };
    format!(
        "- {warn}posted {} of {} defect(s) · {} already on the PR (craft-finding marker), not posted again · {reason}{to_file}{failed}{no_file}",
        p.posted, p.requested, p.already
    )
}

/// The report section of the doubtful findings, numbered as the run record keeps them
/// (`doubtfulSection`); '' when none and nothing to say. `note`: why the outside-the-diff sign was
/// not applied, or ''.
fn doubtful_section(doubtful: &[(Value, Vec<String>)], note: &str) -> String {
    let warn = if note.is_empty() {
        String::new()
    } else {
        format!(" ⚠️ {}", plain(note))
    };
    if doubtful.is_empty() {
        return if note.is_empty() {
            String::new()
        } else {
            format!("\n\n{DOUBTFUL_HEADING}\n- none ·{warn}\n")
        };
    }
    let lines: Vec<String> = doubtful
        .iter()
        .enumerate()
        .map(|(i, (f, reasons))| {
            // What a lens wrote of it, plain: no escape reaches the report.
            let file = plain(&text(f, "file"));
            format!(
                "{}. {} · `{}:{}` · {} · doubtful: {}",
                i + 1,
                plain(&text(f, "severity")),
                if file.is_empty() { "?" } else { &file },
                line(f),
                plain(&text(f, "title")),
                plain(&reasons.join("; "))
            )
        })
        .collect();
    format!(
        "\n\n{DOUBTFUL_HEADING}\nNot posted on the PR: each waits for the reviewer's choice — ask the author (a question comment), post it as a defect, or do not post it. The sorting changes nothing in the verdict.{warn}\n{}\n",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Posted, doubtful_section, posted_line};

    fn esc(t: &str) -> String {
        format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}")
    }

    fn plain(out: &str) {
        assert!(!out.contains('\u{1b}') && !out.contains('\u{7}'), "{out:?}");
    }

    /// A doubtful finding and why its sign was not applied reach the report plain (realm
    /// @nick/craft, node #858).
    #[test]
    fn a_doubtful_finding_is_listed_plain() {
        let f =
            json!({"severity": esc("Low"), "file": esc("a.rs"), "line": 2, "title": esc("a bug")});
        let out = doubtful_section(&[(f, vec![esc("outside the diff")])], &esc("git said no"));
        assert!(
            out.contains("1. Low · `a.rs:2` · a bug · doubtful: outside the diff"),
            "{out}"
        );
        assert!(out.contains(" ⚠️ git said no"), "{out}");
        plain(&out);
    }

    /// What gh said of posting — the reason and its failure — reaches the report plain.
    #[test]
    fn what_gh_said_of_posting_is_plain() {
        let p = |requested, posted| Posted {
            requested,
            posted,
            reason: esc("PR #3"),
            error: esc("HTTP 502"),
            ..Posted::default()
        };
        let some = posted_line(&p(2, 1));
        assert!(some.contains("· PR #3 · gh failed: HTTP 502"), "{some}");
        plain(&some);
        let none = posted_line(&p(2, 0));
        assert!(none.ends_with("(2 defect(s)): PR #3"), "{none}");
        plain(&none);
        let asked_none = posted_line(&p(0, 0));
        assert_eq!(asked_none, "- PR #3");
    }
}
