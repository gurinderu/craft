//! A triage run asks its model before its first task, as every native run does by default (realm
//! @nick/craft, node #923): a model the host refuses stops it there, nothing dispatched.

use super::fixture::Bench;

#[test]
fn a_triage_whose_model_the_host_refuses_stops_at_start_with_no_task() {
    let b = Bench::new();
    crate::common::write_executable(
        &b.path("host"),
        "#!/bin/sh\ncat > /dev/null\necho x >> \"$FIXTURE/calls\"\necho \"ERROR: The 'gpt-x' model is not supported when using Codex with a ChatGPT account.\" >&2\nexit 1\n",
    )
    .unwrap();
    let out = b
        .preflighted("codex", "ok")
        .arg("--repo")
        .arg(b.path("repo"))
        .arg("--report")
        .arg(b.path("report.md"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 1);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("preflight: Codex's own model was refused before any task ran: ERROR: The 'gpt-x' model is not supported"),
        "{said}"
    );
    let calls = std::fs::read_to_string(b.path("calls")).unwrap();
    assert_eq!(calls.lines().count(), 1, "the probe alone ran");
}

#[cfg(target_os = "linux")]
const WRITE_TRIAGE_GATHER: &str = r"
import fs from 'node:fs';
const run = process.env.FIXTURE + '/run';
const state = JSON.parse(fs.readFileSync(run + '/state.json', 'utf8'));
fs.mkdirSync(run + '/answers', {recursive: true});
const task = state.tasks.find(t => t.state === 'pending');
fs.writeFileSync(run + '/answers/' + task.id + '.json', JSON.stringify({source: 'review', findings: []}) + '\n');
";

#[cfg(target_os = "linux")]
const TRIAGE_SHIM: &str = r#"#!/bin/sh
case " $* " in
  *" --output-schema "*)
    if [ "$CRASH_WINDOW" = "1" ]; then
      node "$FIXTURE/write-gather.mjs"
      echo $$ > "$FIXTURE/host-pid.tmp"
      mv "$FIXTURE/host-pid.tmp" "$FIXTURE/host-pid"
      touch "$FIXTURE/ready"
      exec sleep 30
    fi
    exec node "$FIXTURE/host.mjs" "$@"
    ;;
  *)
    cat > /dev/null
    if [ "$PROBE_FAIL" = "1" ]; then
      echo boom >&2
      exit 1
    fi
    out=""
    prev=""
    for arg in "$@"; do
      if [ "$prev" = "-o" ]; then out="$arg"; fi
      prev="$arg"
    done
    if [ -n "$out" ]; then printf 'OK\n' > "$out"; fi
    exit 0
    ;;
esac
"#;

#[cfg(target_os = "linux")]
#[expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
fn start_triage_and_sigkill(b: &Bench, inconclusive: bool) {
    std::fs::write(b.path("write-gather.mjs"), WRITE_TRIAGE_GATHER).unwrap();
    crate::common::write_executable(&b.path("host"), TRIAGE_SHIM).unwrap();
    let mut child = b
        .preflighted("codex", "ok")
        .env("CRASH_WINDOW", "1")
        .env("PROBE_FAIL", if inconclusive { "1" } else { "0" })
        .arg("--repo")
        .arg(b.path("repo"))
        .arg("--report")
        .arg(b.path("report.md"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .arg("--no-recall")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !b.path("ready").exists() && std::time::Instant::now() < bound {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(b.path("ready").exists(), "task never reached crash window");
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(kill.success());
    let _status = child.wait().unwrap();
    if let Ok(pid) = std::fs::read_to_string(b.path("host-pid")) {
        let _reaped = std::process::Command::new("kill")
            .args(["-KILL", pid.trim()])
            .status();
    }
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture failures must fail the owning test"
)]
fn triage_sigkill_resume(inconclusive: bool) {
    let b = Bench::new();
    start_triage_and_sigkill(&b, inconclusive);
    // Resume with a succeeding probe for the remaining plan step.
    let out = b
        .preflighted("codex", "ok")
        .env("CRASH_WINDOW", "0")
        .env("PROBE_FAIL", "0")
        .arg("--run")
        .arg(b.path("run"))
        .output()
        .unwrap();
    b.expect(&out, 0);
    let warning = "preflight: Codex's own model could not be checked before its first task";
    let state = super::fixture::read(&b.path("run/state.json"));
    let plan = super::fixture::read(&b.path("run/plan.json"));
    let events = String::from_utf8_lossy(&out.stderr);
    let has_degraded_event = events.lines().any(|line| {
        serde_json::from_str::<serde_json::Value>(line).is_ok_and(|e| {
            e["type"] == "degraded" && e["note"].as_str().is_some_and(|s| s.contains(warning))
        })
    });
    assert_eq!(craft_step::noted::left(&b.path("run")), None);
    let degraded = state["degraded"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let matches = degraded
        .iter()
        .filter(|n| n.as_str().is_some_and(|s| s.contains(warning)))
        .count();
    assert_eq!(matches, usize::from(inconclusive), "{state}");
    assert_eq!(
        plan["plan_markdown"]
            .as_str()
            .unwrap()
            .contains("> **DEGRADED**"),
        inconclusive,
        "{plan}"
    );
    assert_eq!(
        plan.to_string().contains("could not be checked"),
        inconclusive,
        "{plan}"
    );
    assert_eq!(has_degraded_event, inconclusive, "stderr events: {events}");
}

#[cfg(target_os = "linux")]
#[test]
fn triage_preflight_warning_survives_sigkill_and_succeeding_resume_probe() {
    triage_sigkill_resume(true);
}

#[cfg(target_os = "linux")]
#[test]
fn triage_clean_probe_produces_no_warning_across_sigkill_and_resume() {
    triage_sigkill_resume(false);
}
