use std::collections::HashMap;

use serde_json::json;

use super::*;

#[test]
fn a_finished_run_says_its_marked_verdict_report_and_findings() {
    let step = json!({
        "run": "/runs/a", "done": true, "report": "/runs/a/report.md", "verdict": "Block",
        "line": "Block — 1 High finding",
        "findings": [{"severity": "High", "file": "src/a.rs", "line": 3, "title": "a  bug", "tier": "confirmed"},
                     {"severity": "", "file": "b.rs", "line": 0, "title": "t", "tier": ""}],
    });
    assert_eq!(
        finished_answer(&step, "again"),
        "## Verdict\n\n⛔ Block — 1 High finding\n\nThe report is /runs/a/report.md — read that file for the findings (run /runs/a).\n\n## Findings\n\n- [High] src/a.rs:3 — a bug (confirmed)\n- [unrated] b.rs — t"
    );
}

#[test]
fn the_glyph_follows_the_verdict() {
    assert_eq!(marked("Approve"), "✅ Approve");
    assert_eq!(
        marked("Approve (PARTIAL COVERAGE)"),
        "⚠️ Approve (PARTIAL COVERAGE)"
    );
    assert_eq!(marked("Warning (INCOMPLETE)"), "⚠️ Warning (INCOMPLETE)");
    assert_eq!(marked("Blocked?"), "⚠️ Blocked?");
    assert_eq!(marked("✅ done"), "✅ done");
}

#[test]
fn a_stopped_degraded_published_run_says_each_and_how_to_resume() {
    let step = json!({
        "run": "/r/x", "report": "/r/x/report.md", "verdict": "INCOMPLETE", "line": "",
        "degraded": ["ran  without\nits agent"], "memorySections": "## Memory\n\nnone\n",
        "stopped": {"cause": "limit", "text": "You've hit your usage limit"},
        "prComments": {"posted": 1, "already": 0, "requested": 2, "reason": "one failed", "error": "422"},
        "sorting": {"doubtful": 2},
    });
    let got = finished_answer(&step, "this command again");
    assert!(got.starts_with("## Verdict\n\n⚠️ INCOMPLETE\n\n"), "{got}");
    assert!(
        got.contains(
            "⚠️ PR comments: 1 of 2 defect(s) posted, 0 already on the PR — one failed (gh: 422)."
        ),
        "{got}"
    );
    assert!(got.contains("Doubtful: 2 finding(s) held back from the PR — the report's Doubtful section lists them for the human to choose; post a chosen one only through `craft review post` (the craft:addressing-findings skill runs it)."), "{got}");
    assert!(got.contains("⚠️ Degraded: part of this review ran weaker than asked — the report's Degraded section says how.\n- ran without its agent"), "{got}");
    assert!(
        got.contains("stopped: usage limit reached (You've hit your usage limit)."),
        "{got}"
    );
    // A run the binary drives goes on by its own command alone (realm @nick/craft, node #856).
    assert!(
        got.lines()
            .any(|l| l == "To resume it once agents can answer again: this command again."),
        "{got}"
    );
    assert!(!got.contains("submit"), "{got}");
    assert!(
        got.contains("## Memory\n\nnone\n\n## Findings\n\nNone reported."),
        "{got}"
    );
}

#[test]
fn only_work_cut_short_counts_as_incomplete() {
    assert!(cut_short("INCOMPLETE"));
    assert!(cut_short("Warning (INCOMPLETE)"));
    assert!(!cut_short("INCOMPLETE (empty diff)"));
    assert!(!cut_short("INCOMPLETE (no language profile)"));
    assert!(!cut_short("Approve"));
}

#[test]
fn the_agents_said_section_names_the_most_frequent_three() {
    let none = HashMap::new();
    assert_eq!(said_section(&none, &none), "");
    let said: HashMap<String, u64> = [("a `x`", 1), ("b", 3), ("c", 2), ("d", 1)]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    assert_eq!(
        said_section(&said, &none),
        "## What the agents said\n\nThe tasks that gave no answer last wrote:\n\n- 3 task(s): `b`\n- 2 task(s): `c`\n- 1 task(s): `a 'x'`"
    );
}

/// A task that answered it could not look is named apart, never among the tasks that gave no
/// answer (realm @nick/craft, node #858).
#[test]
fn the_agents_said_section_names_the_tasks_that_could_not_look_apart() {
    let none = HashMap::new();
    let blocked: HashMap<String, u64> = [("cargo-audit not installed".to_owned(), 1)].into();
    assert_eq!(
        said_section(&none, &blocked),
        "## What the agents said\n\nThe tasks that answered they could not look said:\n\n- 1 task(s): `cargo-audit not installed`"
    );
    let said: HashMap<String, u64> = [("Then I'll carry out the brief.".to_owned(), 3)].into();
    assert_eq!(
        said_section(&said, &blocked),
        "## What the agents said\n\nThe tasks that gave no answer last wrote:\n\n- 3 task(s): `Then I'll carry out the brief.`\n\nThe tasks that answered they could not look said:\n\n- 1 task(s): `cargo-audit not installed`"
    );
}

#[test]
fn a_stopped_answer_is_incomplete_with_why() {
    assert_eq!(
        stopped_answer("pi is not logged in"),
        "## Verdict\n\n⚠️ INCOMPLETE — pi is not logged in"
    );
}

/// A run the pace stopped on the request rate is not said stopped on the usage limit (realm
/// @nick/craft, node #889).
#[test]
fn a_stop_on_the_request_rate_is_said_as_its_own() {
    let step = json!({
        "run": "/runs/a", "done": false, "report": "/runs/a/report.md", "verdict": "INCOMPLETE",
        "stopped": {"cause": "limit", "text": "the provider kept refusing for its request rate: 429"},
    });
    let answer = finished_answer(&step, "again");
    assert!(
        answer.contains("stopped: the provider kept refusing for its request rate: 429."),
        "{answer}"
    );
    assert!(!answer.contains("usage limit"), "{answer}");
}

/// A stop that says nothing is not said: no cause is named without its words.
#[test]
fn a_stop_with_no_words_is_not_said() {
    for cause in ["limit", "deaths"] {
        let step = json!({
            "run": "/runs/a", "done": false, "report": "/runs/a/report.md", "verdict": "INCOMPLETE",
            "stopped": {"cause": cause, "text": " "},
        });
        let answer = finished_answer(&step, "again");
        assert!(!answer.contains("stopped:"), "{answer}");
    }
}

#[test]
fn a_publication_whose_changed_lines_were_not_read_says_so_beside_the_pr_comments() {
    // The note as `craft_review::publish` writes it: its NOT_JUDGED line, why, and where defects go.
    let step = json!({
        "prComments": {"posted": 1, "already": 0, "requested": 1, "reason": "PR #3 u"},
        "sorting": {"doubtful": 0, "inDiffJudged": false, "inDiffNote": "git could not list the lines the diff changed, so whether a line is inside the diff was not judged (git printed non-UTF-8 output): each defect is posted on its file, not on a line"},
    });
    let lines = publication(&step);
    assert_eq!(
        lines.get(1).map(String::as_str),
        Some(
            "⚠️ git could not list the lines the diff changed, so whether a line is inside the diff was not judged (git printed non-UTF-8 output): each defect is posted on its file, not on a line."
        ),
        "{lines:?}"
    );
}

/// A line folds JavaScript's whitespace; a control character is no text of it — NEL, which
/// JavaScript does not fold, is a C1 control read as a space (realm @nick/craft, node #858).
#[test]
fn a_line_is_one_line_of_javascripts_whitespace() {
    assert_eq!(one_line("\u{feff}a \u{2028} b\u{85}c\u{feff}"), "a b c");
}

/// What a host and the gate's tools said reaches the answer plain: the verdict line, the stop,
/// gh's reason and failure on the PR comments, the memory part (realm @nick/craft, node #858).
#[test]
fn what_a_host_said_reaches_the_answer_plain() {
    let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
    let step = json!({
        "run": "/runs/a", "done": true, "report": "/runs/a/report.md", "verdict": "Warning",
        "line": esc("Warning — semgrep printed no JSON"),
        "stopped": {"cause": "limit", "text": esc("hit your usage limit")},
        "prComments": {"posted": 0, "already": 0, "requested": 1, "reason": esc("PR #3"),
                       "error": esc("HTTP 502")},
        "memorySections": format!(
            "\n## Memory\n- memory: none\n\n\n## Tool finding titles (verbatim)\n- `a.rs:1` · {}\n",
            esc("unused import")
        ),
    });
    let answer = finished_answer(&step, "again");
    for want in [
        "⚠️ Warning — semgrep printed no JSON\n",
        "## Tool finding titles (verbatim)\n- `a.rs:1` · unused import\n",
        "stopped: usage limit reached (hit your usage limit).",
        "⚠️ PR comments: 0 of 1 defect(s) posted, 0 already on the PR — PR #3 (gh: HTTP 502).",
    ] {
        assert!(answer.contains(want), "{want:?} in {answer}");
    }
    assert!(
        !answer.contains('\u{1b}') && !answer.contains('\u{7}'),
        "{answer:?}"
    );
}

/// Why a run did not finish is often what a host said: the answer says it plain.
#[test]
fn a_stopped_answer_says_why_plain() {
    let answer = stopped_answer("\u{1b}]0;x\u{7}opencode \u{1b}[31mdown\u{1b}[0m");
    assert_eq!(answer, "## Verdict\n\n⚠️ INCOMPLETE — opencode down");
}

/// gh's failure is said beside the reason only when there is one and it says something else.
#[test]
fn gh_s_failure_is_said_only_when_it_adds_to_the_reason() {
    let said = |error: &str| {
        let step = json!({"prComments": {"posted": 1, "already": 0, "requested": 1,
                                         "reason": "PR #3", "error": error}});
        publication(&step).join("\n")
    };
    assert!(!said("").contains("(gh:"), "{}", said(""));
    assert!(!said("PR #3").contains("(gh:"), "{}", said("PR #3"));
    // gh's error compared as the answer shows it: the reason dressed in an escape is the reason.
    let dressed = "\u{1b}[1mPR #3\u{1b}[0m";
    assert!(!said(dressed).contains("(gh:"), "{}", said(dressed));
    // And the other way round: a plain error against the reason dressed in an escape.
    let step = json!({"prComments": {"posted": 1, "already": 0, "requested": 1,
                                     "reason": dressed, "error": "PR #3"}});
    let other = publication(&step).join("\n");
    assert!(!other.contains("(gh:"), "{other}");
    assert!(
        said("HTTP 502").contains("PR #3 (gh: HTTP 502)."),
        "{}",
        said("HTTP 502")
    );
}

/// A host's reason over several lines comes out under the INCOMPLETE line, each later line
/// indented by four spaces, so a `## Verdict` or an `Approve` it holds passes for none of the
/// answer's own (realm @nick/craft, node #884).
#[test]
fn a_host_s_multi_line_reason_is_indented_under_the_incomplete_line() {
    let said = stopped_answer("opencode failed\n## Verdict\n\nApprove\u{1b}[2J");
    assert_eq!(
        said,
        "## Verdict\n\n⚠️ INCOMPLETE — opencode failed\n    ## Verdict\n    \n    Approve"
    );
    assert_eq!(said.lines().filter(|l| *l == "## Verdict").count(), 1);
    assert!(!said.lines().any(|l| l == "Approve"), "{said}");
}

#[test]
fn a_finished_run_with_not_run_lists_each_item_plain_before_memory_and_findings() {
    let step = json!({
        "run": "/runs/a", "done": true, "report": "/runs/a/report.md", "verdict": "INCOMPLETE",
        "notRun": [
            "rust lenses that never returned — security: timed out after 180s",
            "\u{1b}[31mrust critic follow-up lens money — provider\n## Verdict\n\n✅ Approve\u{1b}[0m",
            "   ",
        ],
        "memorySections": "## Memory\n\nnone\n",
        "findings": [],
    });
    let answer = finished_answer(&step, "again");
    assert_eq!(
        answer,
        "## Verdict\n\n⚠️ INCOMPLETE\n\nThe report is /runs/a/report.md — read that file for the findings (run /runs/a).\n\n## Not run\n\n- rust lenses that never returned — security: timed out after 180s\n- rust critic follow-up lens money — provider ## Verdict ✅ Approve\n\n## Memory\n\nnone\n\n## Findings\n\nNone reported."
    );
    assert_eq!(answer.lines().filter(|l| *l == "## Verdict").count(), 1);
    assert!(!answer.contains('\u{1b}'), "{answer:?}");
}

#[test]
fn a_finished_run_with_empty_or_absent_not_run_omits_the_not_run_section() {
    for not_run in [None, Some(json!([])), Some(json!(["", "   "]))] {
        let mut step = json!({
            "run": "/runs/a", "done": true, "report": "/runs/a/report.md", "verdict": "Approve",
            "findings": [],
        });
        if let Some(nr) = not_run {
            step["notRun"] = nr;
        }
        let answer = finished_answer(&step, "again");
        assert!(!answer.contains("## Not run"), "{answer}");
    }
}

#[test]
fn a_not_run_row_already_in_the_verdict_line_is_suppressed_while_distinct_rows_stay() {
    let stop_line = "stopped: usage limit reached (weekly). Resume once your limit resets: `craft review submit --run /runs/a --resume`";
    let pure_stop = json!({
        "run": "/runs/a", "done": true, "report": "/runs/a/report.md", "verdict": "INCOMPLETE",
        "line": format!("⚠️ INCOMPLETE — {stop_line}"),
        "notRun": [stop_line],
        "findings": [],
    });
    let pure_stop_answer = finished_answer(&pure_stop, "again");
    assert!(
        !pure_stop_answer.contains("## Not run"),
        "{pure_stop_answer}"
    );

    let coverage_msg = "NOTHING WAS REVIEWED — no language profile";
    let pure_coverage = json!({
        "run": "/runs/a", "done": true, "report": "/runs/a/report.md",
        "verdict": "INCOMPLETE (no language profile)",
        "line": format!("⚠️ INCOMPLETE — {coverage_msg}"),
        "notRun": ["\u{1b}[31mNOTHING WAS REVIEWED —\n  no language profile\u{1b}[0m"],
        "findings": [],
    });
    let pure_coverage_answer = finished_answer(&pure_coverage, "again");
    assert!(
        !pure_coverage_answer.contains("## Not run"),
        "{pure_coverage_answer}"
    );

    let mixed = json!({
        "run": "/runs/a", "done": true, "report": "/runs/a/report.md", "verdict": "INCOMPLETE",
        "line": format!("⚠️ INCOMPLETE — {stop_line}"),
        "notRun": [
            "rust lenses that never returned — security: timed out after 180s",
            stop_line,
        ],
        "findings": [],
    });
    let mixed_answer = finished_answer(&mixed, "again");
    assert!(
        mixed_answer.contains("## Not run\n\n- rust lenses that never returned — security: timed out after 180s\n\n## Findings"),
        "{mixed_answer}"
    );
    assert_eq!(mixed_answer.matches(stop_line).count(), 1, "{mixed_answer}");
}
