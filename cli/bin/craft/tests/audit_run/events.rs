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
        assert_eq!(event["finished"], false);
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

/// What a host whose call returns once the run has begun waits for (realm @nick/craft, node
/// #1093): the audit taken as its gate begins, then its directory, named once.
#[test]
fn a_new_audit_says_it_was_taken_and_then_names_its_directory() {
    let b = Bench::new();
    let out = b.start("codex", "ok");
    assert_eq!(result(&out)["finished"], true);
    let said: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let at = |kind: &str, key: &str, value: &str| {
        said.iter()
            .position(|e| e["type"] == kind && e[key] == value)
            .unwrap_or_else(|| panic!("no {kind} {value}: {said:#?}"))
    };
    let run = b.path("run").display().to_string();
    let prepared = at("phase", "name", "prepare");
    let identified = at("run_identified", "run", &run);
    assert!(at("phase", "name", "start") < prepared && prepared < identified);
    let every = said.iter().filter(|e| e["type"] == "run_identified");
    assert_eq!(every.count(), 1);
}
