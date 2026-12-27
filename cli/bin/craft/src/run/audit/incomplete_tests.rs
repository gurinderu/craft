//! A pass that read or judged less than it had to, a step naming no verdict or report, and a stop:
//! each answered as not finished, never with a stale verdict, report or "filed again" line.
use super::*;

#[tokio::test]
async fn an_incomplete_pass_unread_or_unjudged_is_never_answered_as_complete() {
    let unfiled = json!({"record": "failed", "lost": ["the run record — read-only"]});
    for extra in [
        json!({"verdict": "INCOMPLETE"}),
        json!({"unread": {"count": 3, "file": "/unread.txt"}}),
        json!({"unjudged": 1}),
        // Its record did not land too: a resume reads what is left, it files no record of this.
        json!({"unread": {"count": 3, "file": "/unread.txt"}, "filing": unfiled}),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.first = Some(pass(&b, &extra));
        let a = b.drive(&f).await;
        assert!(!a.finished, "{extra}: {}", a.text);
        assert!(a.text.contains("The audit is INCOMPLETE."), "{}", a.text);
        assert!(a.text.contains("To read what it left: "), "{}", a.text);
        assert!(!a.text.contains("filed again"), "{}", a.text);
    }
}

#[tokio::test]
async fn an_unjudged_pass_counts_its_unjudged_findings_and_a_whole_one_names_none() {
    for (unjudged, said) in [(1, true), (0, false)] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.first = Some(pass(&b, &json!({"unjudged": unjudged})));
        let a = b.drive(&f).await;
        assert_eq!(!a.finished, said, "{}", a.text);
        assert_eq!(
            a.text
                .contains("1 finding(s) at Medium or above were left unjudged."),
            said,
            "{}",
            a.text
        );
        assert_eq!(a.text.contains("left unjudged"), said, "{}", a.text);
    }
}

#[tokio::test]
async fn an_incomplete_pass_says_what_the_agents_that_gave_no_answer_wrote() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.inner = b.fake(vec![Spec("a", "FAIL", None)]);
    f.first = Some(pass(&b, &json!({"unread": {"count": 1, "file": "/u"}})));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert!(a.text.contains("## What the agents said"), "{}", a.text);
    assert!(a.text.contains("`boom`"), "{}", a.text);
}

#[tokio::test]
async fn a_pass_whose_report_or_verdict_is_missing_advertises_neither() {
    for broken in ["no report file", "no verdict"] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        let mut step = pass(&b, &json!({}));
        if broken == "no verdict" {
            step.as_object_mut().unwrap().remove("verdict");
        } else {
            std::fs::remove_file(b.path("run/report.md")).unwrap();
        }
        f.first = Some(step);
        let a = b.drive(&f).await;
        assert!(!a.finished, "{}", a.text);
        assert!(a.text.starts_with("Audit incomplete: "), "{}", a.text);
        let step = a.step.unwrap();
        assert!(step.get("verdict").is_none() && step.get("report").is_none());
    }
}

#[tokio::test]
async fn a_stop_is_answered_with_how_to_resume_this_command_and_never_as_a_pass() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.first = Some(json!({"run": b.path("run"), "done": true, "phase": "lens",
        "stopped": {"cause": "limit", "text": "wait until tomorrow"}, "verdict": "STALE",
        "report": b.path("run/report.md")}));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert!(
        a.text.contains(
            "Audit stopped: stopped: usage limit reached (wait until tomorrow).\n\nTo resume it: this command again"
        ),
        "{}",
        a.text
    );
    assert!(!a.text.contains("STALE"));
    let step = a.step.unwrap();
    assert!(step.get("verdict").is_none() && step.get("report").is_none());
}

/// What the gate's tools and the agents said reaches the audit's answer plain: its gate line, the
/// dimensions not run, what it noted (realm @nick/craft, node #858).
#[tokio::test]
async fn what_the_pass_said_is_answered_plain() {
    let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.first = Some(pass(
        &b,
        &json!({"line": esc("rust: red"), "dimensionsNotRun": [esc("dead-code: NOT RUN (no knip)")],
                "notes": [esc("a note")]}),
    ));
    let a = b.drive(&f).await;
    for said in ["rust: red", "- dead-code: NOT RUN (no knip)", "- a note"] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
    assert!(
        !a.text.contains('\u{1b}') && !a.text.contains('\u{7}'),
        "{:?}",
        a.text
    );
}

/// A stop whose words end with a period is said with that one period (realm @nick/craft, node
/// #758).
#[tokio::test]
async fn a_stop_ending_with_a_period_is_said_with_one() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.first = Some(json!({"run": b.path("run"), "done": true, "phase": "lens",
        "stopped": {"cause": "deaths", "text": "the agents went away.", "told": true}}));
    let a = b.drive(&f).await;
    assert!(
        a.text
            .starts_with("Audit stopped: stopped: the agents went away.\n\nTo resume it: "),
        "{}",
        a.text
    );
    assert!(!a.text.contains(".."), "{}", a.text);
}

/// A signal while the audit started: its answer names the way to go on when the start's own error
/// says how to start again, as a cut gate's does, and none when it ended on anything else.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_start_a_signal_met_names_a_way_to_go_on_only_when_its_own_error_does() {
    let mut b = Bench::new(HostKind::Codex);
    b.stop_after = Some((Duration::from_millis(50), 143));
    let mut f = audit(&b);
    f.inner.slow_start = Some(std::cell::Cell::new(false));
    f.inner.start_fails = Some("writing the state: disk full");
    let a = b.drive(&f).await;
    assert!(!a.finished && !a.says_next, "{}", a.text);
    assert!(
        a.text
            .contains("the start ended: writing the state: disk full."),
        "{}",
        a.text
    );
}
