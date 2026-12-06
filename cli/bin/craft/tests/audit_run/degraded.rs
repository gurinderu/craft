#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "fixture failures must fail the owning test"
)]
//! A task that runs weaker than asked — here one naming a consumer agent the repository does not
//! have, which runs on the bare task prompt — is said in the answer; when its round is cut short by
//! a signal, the note waits in the run and the resume still says it (realm @nick/craft, node #752).
//! No audit profile names a lens agent today, so the stopped state is given one, as a task that
//! names one carries it.
use serde_json::{Value, json};

use super::fixture::{Bench, read, result, stdout};

const NOTE: &str = "task(s) named `house-reviewer`, whose prompt body the Codex driver did not find, and ran on the bare task prompt";

/// A stopped audit whose first held task names `house-reviewer`.
fn held(b: &Bench) {
    b.expect(&b.start("codex", "limit"), 1);
    set_agent(b, Some("house-reviewer"));
}

fn set_agent(b: &Bench, agent: Option<&str>) {
    let path = b.path("run/state.json");
    let mut state = read(&path);
    let task = state["tasks"][0].as_object_mut().unwrap();
    match agent {
        Some(a) => task.insert("consumerAgent".into(), json!(a)),
        None => task.remove("consumerAgent"),
    };
    std::fs::write(&path, serde_json::to_string_pretty(&state).unwrap()).unwrap();
}

#[test]
fn a_task_on_the_bare_prompt_is_said_in_the_answer_and_kept_in_the_state() {
    let b = Bench::new();
    held(&b);
    let out = b.resume("codex", "ok");
    b.expect(&out, 0);
    let said = stdout(&out);
    assert!(
        said.contains("Part of the audit ran weaker than asked:\n- round 1: 1 "),
        "{said}"
    );
    assert!(said.contains(NOTE), "{said}");
    let degraded = read(&b.path("run/state.json"))["degraded"].clone();
    assert!(degraded[0].as_str().unwrap().contains(NOTE), "{degraded}");
    assert_eq!(result(&out)["exit_code"], 0);
}

/// An answer given though opencode refused one of its reads stands, and the answer says that task
/// ran weaker than asked, the refusal named; with nothing refused it says nothing of the kind
/// (realm @nick/craft, node #857).
#[test]
fn an_answer_despite_a_refused_read_is_said_degraded_and_one_without_is_not() {
    for refuse in [true, false] {
        let b = Bench::new();
        let mut command = b.command("opencode", "ok");
        if refuse {
            command.env("REFUSE", "1");
        }
        let out = command
            .arg("--cwd")
            .arg(b.path("repo"))
            .arg("--run-dir")
            .arg(b.path("run"))
            .output()
            .unwrap();
        b.expect(&out, 0);
        let said = stdout(&out);
        let refused = "OpenCode refused read(/elsewhere/x) to ";
        assert_eq!(said.contains(refused), refuse, "{said}");
        assert_eq!(
            said.contains("Part of the audit ran weaker than asked:"),
            refuse,
            "{said}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_round_a_signal_cut_short_keeps_its_note_for_the_resume_to_say() {
    let b = Bench::new();
    held(&b);
    let child = b
        .command("codex", "hang")
        .arg("--run")
        .arg(b.path("run"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while !b.path("pid").exists() && std::time::Instant::now() < bound {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let term = std::process::Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(term.success());
    let out = child.wait_with_output().unwrap();
    b.expect(&out, 143);
    // Set aside where no step holding the run forgets it: this driver holds no lock on the run.
    let aside = craft_step::noted::left(&b.path("run")).expect("the round's note kept");
    let kept: Value = read(&aside);
    assert!(kept[0].as_str().unwrap().contains(NOTE), "{kept}");
    // The resume's own round names no agent: only the kept note can say it.
    set_agent(&b, None);
    let out = b.resume("codex", "ok");
    b.expect(&out, 0);
    assert!(stdout(&out).contains(NOTE), "{}", stdout(&out));
    assert_eq!(
        craft_step::noted::left(&b.path("run")),
        None,
        "taken and forgotten"
    );
}

/// A task whose host reported a provider's error fails naming it, not only the missing answer
/// (realm @nick/craft, node #639).
#[test]
fn a_provider_error_the_host_reported_is_named_in_the_task_s_failure() {
    let b = Bench::new();
    b.start("codex", "provider-error");
    let state = read(&b.path("run/state.json"));
    let said = "no answer came back; its host reported: ERROR: We are currently experiencing high demand, which may cause temporary errors.";
    let tasks = state["tasks"].as_array().unwrap();
    assert!(tasks.iter().any(|t| t["error"] == json!(said)), "{state}");
}
