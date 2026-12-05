//! A step that failed while the audit still had work it would have handed out: said in the answer,
//! whatever the rest of the step lets the answer say, and never as a lost write.
use super::*;
use crate::run::recovered::tests::finished;

#[tokio::test]
async fn a_refused_resume_of_an_audit_with_work_left_says_why_in_its_answer_not_as_a_lost_write() {
    for (extra, left) in [
        (json!({"unread": {"count": 1, "file": "/u"}}), true),
        (json!({"unjudged": 1}), true),
        (json!({}), false),
        // No finding unjudged is no work left, however the step spells it.
        (json!({"unjudged": 0}), false),
    ] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        f.ended = Some(finished(&pass(&b, &extra)));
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

#[tokio::test]
async fn a_failed_step_on_an_audit_with_work_left_is_said_even_when_its_report_cannot_be_read() {
    for broken in ["report", "verdict"] {
        let b = Bench::new(HostKind::Codex);
        let mut f = audit(&b);
        let mut status = pass(&b, &json!({"unread": {"count": 1, "file": "/u"}}));
        if broken == "report" {
            std::fs::remove_file(b.path("run/report.md")).unwrap();
        } else {
            status.as_object_mut().unwrap().remove("verdict");
        }
        f.ended = Some(finished(&status));
        let run = b.path("run");
        let a = b.drive_from(&f, Some(&run)).await;
        assert!(!a.finished, "{broken}: {}", a.text);
        assert!(
            a.text.starts_with("Audit incomplete: "),
            "{broken}: {}",
            a.text
        );
        assert!(
            a.text.contains(
                "Its last step, which would have gone on with it, failed: lost submit response."
            ),
            "{broken}: {}",
            a.text
        );
    }
}
