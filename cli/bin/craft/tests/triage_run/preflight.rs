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
