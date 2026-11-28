//! A step whose response was lost, recovered from the audit's `status`: its stop wins, a complete
//! pass's record filed again, no pass opened over what is left, nothing established unread.
use super::*;

#[tokio::test]
async fn a_lost_submit_recovers_a_held_stop_from_status_naming_the_lost_step() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    f.status = Some(json!({"run": b.path("run"), "done": false, "phase": "lens",
        "stopped": {"cause": "limit", "text": "wait"}}));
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
async fn a_lost_submit_refiles_a_complete_pass_but_never_opens_a_pass_over_what_is_left() {
    for (extra, refiled) in [
        (json!({}), true),
        (json!({"unread": {"count": 1, "file": "/u"}}), false),
        (json!({"unjudged": 2}), false),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        let mut status = pass(&b, &extra);
        status["filing"] = json!({"record": "failed", "lost": ["the run record — x"]});
        f.status = Some(status.clone());
        status["filing"] = json!({"record": "filed", "lost": []});
        f.refile = Some(status);
        let a = b.drive(&f).await;
        let calls = f.calls.borrow();
        assert_eq!(calls.len(), if refiled { 2 } else { 1 }, "{extra}");
        if refiled {
            assert!(calls[1].resume);
            assert!(a.finished, "{}", a.text);
            assert!(!a.text.contains("filed again"), "{}", a.text);
        } else {
            assert!(!a.finished, "{}", a.text);
        }
    }
}

#[tokio::test]
async fn an_unreadable_status_after_a_lost_submit_establishes_nothing() {
    for status in [None, Some(json!({"done": false, "phase": "verify"}))] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.status = status;
        let a = b.drive(&f).await;
        assert!(!a.finished);
        for said in [
            "Audit incomplete:",
            "lost submit response",
            "The audit's completion could not be established",
            "No finished pass was established",
        ] {
            assert!(a.text.contains(said), "{said}: {}", a.text);
        }
        assert!(a.step.is_none());
    }
}

#[tokio::test]
async fn a_refiling_that_hands_out_work_leaves_the_audit_unfinished_and_names_the_lost_step() {
    for (task, limited) in [("do a", false), ("LIMIT", true)] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.inner = b.fake(vec![Spec("a", task, None)]);
        let mut status = pass(&b, &json!({}));
        status["filing"] = json!({"record": "failed", "lost": []});
        f.status = Some(status);
        f.refile = Some(json!({"run": b.path("run"), "done": false, "phase": "lens", "tasks": []}));
        let a = b.drive(&f).await;
        assert_eq!(f.calls.borrow().len(), 2);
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
async fn a_refused_resume_of_an_audit_with_work_left_says_why_in_its_answer_not_as_a_lost_write() {
    for (extra, left) in [
        (json!({"unread": {"count": 1, "file": "/u"}}), true),
        (json!({"unjudged": 1}), true),
        (json!({}), false),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.status = Some(pass(&b, &extra));
        let run = b.path("run");
        let a = b.drive_from(&f, Some(&run)).await;
        assert_eq!(f.calls.borrow().len(), 1, "{extra}");
        assert_eq!(a.finished, !left, "{extra}: {}", a.text);
        assert_eq!(
            a.text.contains(
                "Its last step, which would have gone on with it, failed: lost submit response."
            ),
            left,
            "{extra}: {}",
            a.text
        );
        assert!(!a.text.contains("Telemetry"), "{extra}: {}", a.text);
    }
}
