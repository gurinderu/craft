//! The audit's event stream end to end, the binary itself run (realm @nick/craft, node #690): a
//! refusal before anything ran ends the way the review's and the triage's do, and a stop that came
//! too late to cut the run leaves it finished.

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
        assert_eq!(event["says_next"], false);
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

/// A stop that comes as the last submit runs cuts nothing: the audit ends on its report, said
/// finished beside the signal's own exit code, which alone would read as a cut run.
#[cfg(target_os = "linux")]
#[test]
fn an_audit_a_late_stop_could_not_cut_is_said_finished_beside_the_signal_s_exit() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let until = |what: &str, done: &dyn Fn() -> bool| {
        let bound = Instant::now() + Duration::from_secs(30);
        while !done() {
            assert!(Instant::now() < bound, "{what}: not in time");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let b = Bench::new();
    let run = b.path("run");
    let child = b
        .new_run("codex", "ok")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    until("the audit opened", &|| run.join("state.json").exists());
    // The submit waits for the run's lock, every task answered.
    let held = craft_step::claude::lock::hold(&run).unwrap();
    let lock = craft_step::claude::lock::file(&run);
    until("the submit waits for the lock", &|| {
        std::fs::read_dir(format!("/proc/{}/fd", child.id()))
            .unwrap()
            .any(|fd| std::fs::read_link(fd.unwrap().path()).is_ok_and(|to| to == lock))
    });
    let kill = std::process::Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    assert!(kill.unwrap().success());
    // The signal is heard by a thread of its own while the submit waits.
    std::thread::sleep(Duration::from_secs(1));
    drop(held);
    let out = child.wait_with_output().unwrap();
    b.expect(&out, 143);
    let event = result(&out);
    assert_eq!(event["exit_code"], 143, "{event}");
    assert_eq!(event["finished"], true, "{event}");
    assert_eq!(event["verdict"], "Approve", "{event}");
    assert!(stdout(&out).contains("The audit is complete."));
}
