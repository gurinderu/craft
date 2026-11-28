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
async fn a_refiling_that_hands_out_work_is_not_taken_as_the_end_and_names_the_lost_step() {
    let b = Bench::new(HostKind::Codex);
    let mut f = audit(&b);
    let mut status = pass(&b, &json!({}));
    status["filing"] = json!({"record": "failed", "lost": []});
    f.status = Some(status);
    f.refile = Some(json!({"run": b.path("run"), "done": false, "phase": "lens", "tasks": []}));
    let a = b.drive(&f).await;
    assert_eq!(f.calls.borrow().len(), 2);
    assert!(
        a.text
            .contains("the step whose response was lost — lost submit response"),
        "{}",
        a.text
    );
    let step = a.step.unwrap();
    assert_eq!(
        step["verdict"], "Approve",
        "the status answers, not the refiling"
    );
    assert_eq!(step["filing"]["record"], "failed");
}
