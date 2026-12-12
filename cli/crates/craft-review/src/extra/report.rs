//! The report's account of the extra lenses, as `extraLensSection` in
//! `integrations/shared/review-extra-lenses.mjs` words it: which ran, how they were chosen, and each gap.

use super::{DISCOVERY_SKIPPED, ExitNote, Extra, Failed, How};
use crate::plain::plain;
use crate::state::RunState;

/// A failed extra lens: what its agent and its failure said, plain on the report.
fn gap_mark(x: &Failed) -> String {
    format!(
        "- \u{26a0}\u{fe0f} coverage gap: {} -- {}; its review did not happen.",
        plain(&x.agent),
        plain(&x.why)
    )
}

fn soft_mark(x: &Failed) -> String {
    format!(
        "- {} could not run: {} (discovered, not named, so no coverage gap).",
        plain(&x.agent),
        plain(&x.why)
    )
}

fn ran_line(ran: &[String], rubric: &str) -> String {
    if ran.is_empty() {
        return "Ran: none.".into();
    }
    let verified = if rubric.is_empty() {
        String::new()
    } else {
        format!(
            " Their findings were verified under the {rubric} profile's rubric, whatever file they cite."
        )
    };
    // Each agent's name as the run or the repository's profile gave it, every control spelled.
    let ran: Vec<String> = ran.iter().map(|a| crate::plain::visible(a)).collect();
    format!("Ran: {}.{verified}", ran.join(", "))
}

/// The line naming what the reviewer's allowed list cut, or would have but for `--all-lenses`
/// (realm @nick/craft, node #844); none when it cut nothing.
fn cut_line(e: &Extra) -> Option<String> {
    if e.cut.is_empty() {
        return None;
    }
    let why = if e.cut_widened {
        "Run by `--all-lenses`, though the reviewer's allowed list would cut them"
    } else {
        "Cut by the reviewer's allowed list"
    };
    Some(format!("{why}: {}.", plain(&e.cut.join(", "))))
}

/// How the lenses were chosen, as the section says it.
fn chosen(how: How) -> &'static str {
    match how {
        How::Listed => "named by the reviewer's allowed list",
        How::Named => "named by the caller (extraLenses)",
        How::Discovered | How::Off => "discovered among the session project's agents",
    }
}

fn exit_section(e: &Extra, exit: &ExitNote) -> String {
    let mut lines: Vec<String> = if e.how == How::Discovered {
        vec![format!("Discovery did not run ({}).", plain(&exit.reason))]
    } else {
        let ran = if exit.needed {
            "Ran: none.".to_owned()
        } else {
            format!(
                "Ran: none. Not needed ({}): there was nothing for them to review.",
                plain(&exit.reason)
            )
        };
        vec![format!("Chosen: {}.", chosen(e.how)), ran]
    };
    lines.extend(cut_line(e));
    lines.extend(e.failed.iter().map(gap_mark));
    format!("\n\n## Extra lenses\n{}\n", lines.join("\n"))
}

fn none_section(discovery: &str) -> String {
    let head = if discovery == DISCOVERY_SKIPPED {
        "Discovery skipped: repo is not this session's project, so its agents were not run on it"
            .to_owned()
    } else if discovery.is_empty() {
        "No repo reviewer found: none of the session project's agents describes itself as reviewing"
            .to_owned()
    } else {
        format!("No repo reviewer found: {}", plain(discovery))
    };
    format!(
        "\n\n## Extra lenses\n{head} -- only the engine's own lenses ran. Name one with `extraLenses: [\"<agent>\"]`.\n"
    )
}

/// The section, once the lenses were reached; when they were off or never reached, only what the
/// reviewer's allowed list cut, and empty when it cut nothing.
#[must_use]
pub fn section(run: &RunState) -> String {
    let e = &run.extra;
    if e.how == How::Off || !e.reached {
        return cut_line(e)
            .map(|l| format!("\n\n## Extra lenses\n{l}\n"))
            .unwrap_or_default();
    }
    if let Some(exit) = &e.exit {
        return exit_section(e, exit);
    }
    if e.how == How::Discovered && e.ran.is_empty() && e.failed.is_empty() {
        return none_section(&e.discovery);
    }
    let rubric = if e.ran.is_empty() {
        ""
    } else {
        run.tracks.first().map_or("", |t| t.profile.as_str())
    };
    let mut lines = vec![
        format!("Chosen: {}.", chosen(e.how)),
        ran_line(&e.ran, rubric),
    ];
    lines.extend(cut_line(e));
    lines.extend(e.failed.iter().map(|x| {
        if e.named(&x.agent) {
            gap_mark(x)
        } else {
            soft_mark(x)
        }
    }));
    format!("\n\n## Extra lenses\n{}\n", lines.join("\n"))
}

#[cfg(test)]
mod spelled_tests {
    /// An extra lens's agent name, as the run or the repository's profile gave it, is spelled in
    /// the line naming what ran (realm @nick/craft, node #884).
    #[test]
    fn the_agents_that_ran_are_spelled() {
        let ran = ["sec\u{1b}]0;t\u{7}".to_owned(), "perf".to_owned()];
        assert_eq!(
            super::ran_line(&ran, ""),
            r"Ran: sec\u001b]0;t\u0007, perf."
        );
    }
}
