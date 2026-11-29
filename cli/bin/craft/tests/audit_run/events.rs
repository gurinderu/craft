//! The audit's event stream end to end, the binary itself run (realm @nick/craft, node #690): a
//! refusal before anything ran ends the way the review's and the triage's do.

use super::fixture::{Bench, result, stdout};

#[test]
fn a_refusal_before_the_host_ends_in_the_event_stream_too() {
    for (extra, said) in [
        (&["--path", "nowhere"][..], "\"nowhere\" holds no file"),
        (
            &["--delegate", "--agents", "review-task"][..],
            "--delegate is opencode's alone",
        ),
    ] {
        let b = Bench::new();
        let out = b.start_with("codex", "ok", extra);
        b.expect(&out, 2);
        // The refusal is the stream's one event, its answer on stdout: the same end as the review's.
        let event = result(&out);
        assert_eq!(event["exit_code"], 2);
        assert!(event["run"].is_null(), "{event}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr).lines().count(),
            1,
            "the refusal is the stream's one event"
        );
        let answer = stdout(&out);
        assert!(answer.starts_with("Audit refused: "), "{answer}");
        assert!(answer.contains(said), "{answer}");
        assert!(answer.contains("Nothing ran"), "{answer}");
        assert!(b.calls().is_empty(), "{said}");
    }
}
