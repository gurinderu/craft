//! A step whose response was lost, recovered as `craft audit recover` recovers it: its stop wins,
//! a complete pass whose record the recovery could not file again names both failures, a pass
//! that leaves work names the lost step as why, a run the binary did not end is stopped with its
//! stop filed, nothing established unread.
use super::*;
use crate::run::recovered::tests::{finished, stopped, unknown, unrecorded};

#[tokio::test]
async fn a_lost_submit_recovers_a_held_stop_naming_the_lost_step() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.ended = Some(finished(
        &json!({"run": b.path("run"), "done": false, "phase": "lens",
        "stopped": {"cause": "limit", "text": "wait"}}),
    ));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    assert!(a.text.contains("Audit stopped: "), "{}", a.text);
    assert!(
        a.text
            .contains("the step whose response was lost — lost submit response"),
        "{}",
        a.text
    );
    assert_eq!(f.calls.borrow().len(), 1);
}

#[tokio::test]
async fn a_complete_pass_answers_for_the_lost_step_only_once_its_record_landed() {
    for (record, lost) in [("filed", false), ("failed", true)] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        let mut status = pass(&b, &json!({}));
        status["filing"] = json!({"record": record, "lost": []});
        f.ended = Some(finished(&status));
        let a = b.drive(&f).await;
        assert!(a.finished, "{}", a.text);
        assert_eq!(
            a.text
                .contains("the step whose response was lost — lost submit response"),
            lost,
            "{record}: {}",
            a.text
        );
        assert_eq!(f.calls.borrow().len(), 1, "the loop refiles nothing itself");
    }
}

#[tokio::test]
async fn a_pass_that_leaves_work_names_the_lost_step_as_why_not_as_a_lost_write() {
    for extra in [
        json!({"unread": {"count": 1, "file": "/u"}}),
        json!({"unjudged": 2}),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        let mut status = pass(&b, &extra);
        status["filing"] = json!({"record": "failed", "lost": []});
        f.ended = Some(finished(&status));
        let a = b.drive(&f).await;
        assert!(!a.finished, "{}", a.text);
        assert!(
            a.text.contains(
                "Its last step, which would have gone on with it, failed: lost submit response."
            ),
            "{extra}: {}",
            a.text
        );
        assert!(
            !a.text.contains("the step whose response was lost"),
            "{extra}: {}",
            a.text
        );
    }
}

#[tokio::test]
async fn an_unreadable_run_after_a_lost_submit_establishes_nothing() {
    for ended in [
        None,
        Some(unknown("taking the run's lock in /r: timed out")),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.ended = ended;
        let a = b.drive(&f).await;
        assert!(!a.finished);
        for said in [
            "Audit incomplete:",
            "lost submit response",
            "status unavailable: ",
            "The audit's completion could not be established",
            "No finished pass was established",
        ] {
            assert!(a.text.contains(said), "{said}: {}", a.text);
        }
        assert!(a.step.is_none());
    }
}

#[tokio::test]
async fn an_audit_the_binary_did_not_finish_is_stopped_where_it_stands_its_stop_filed() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.ended = Some(stopped(
        &b.path("run"),
        "",
        "verify",
        &json!({"filed": false, "lost": ["the run record — down"]}),
    ));
    let a = b.drive(&f).await;
    assert!(!a.finished);
    for said in [
        "Audit incomplete: lost submit response; the binary reports phase verify.",
        crate::run::refiled::NOT_LANDED,
        "the run record — down",
    ] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
    assert!(
        !a.text.contains("No finished pass was established"),
        "{}",
        a.text
    );
}

#[tokio::test]
async fn a_refiling_that_hands_out_work_leaves_the_audit_unfinished_and_names_the_lost_step() {
    for (task, limited) in [("do a", false), ("LIMIT", true)] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.inner = b.fake(vec![Spec("a", task, None)]);
        f.ended = Some(unrecorded(
            "Approve",
            "/r.md",
            crate::recover::stepped::HANDED_OUT,
        ));
        let a = b.drive(&f).await;
        assert!(!a.finished, "{}", a.text);
        let limit = if limited {
            "usage limit reached: ERROR: You've hit your usage limit. Try again in 3 hours.; "
        } else {
            ""
        };
        let said = format!(
            "Audit incomplete: {limit}lost submit response; filing the finished run's record again handed out new work instead, so the run is not finished.\n\nTo resume it: this command again"
        );
        assert!(a.text.contains(&said), "{said}: {}", a.text);
        let run = b.path("run").display().to_string();
        assert_eq!(
            a.text.matches(&run).count(),
            1,
            "the run named once: {}",
            a.text
        );
        assert!(!a.text.contains("The audit is complete"), "{}", a.text);
        assert!(a.step.is_none());
    }
}

#[tokio::test]
async fn a_cut_run_whose_lost_resume_was_recovered_says_what_its_filing_did() {
    let b = Bench::new(HostKind::Codex);
    let (run, repo) = (b.path("run"), tempfile::tempdir().unwrap());
    crate::unfinished::tests::kinds::audit(&run, repo.path(), craft_audit::state::Phase::Lens);
    let mut state = craft_audit::state::load(&run).unwrap();
    state.gate_cut = true;
    craft_audit::state::save(&run, &state).unwrap();
    let mut f = audit(&b);
    f.ended = Some(stopped(
        &run,
        "",
        "lens",
        &json!({"filed": true, "lost": []}),
    ));
    let a = b.drive_from(&f, Some(&run)).await;
    assert!(!a.finished);
    for said in [
        "was cut short while its mechanical gate ran",
        "The stop's INCOMPLETE record is in the run store.",
    ] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
}
