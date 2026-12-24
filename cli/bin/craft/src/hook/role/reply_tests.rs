use std::collections::HashMap;
use std::path::Path;

use serde_json::{Value, json};

use super::judge::tests::{Fake, HEAD, NEWER, OLD};
use super::{REASON, run};
use crate::hook::role::{Ctx, Run};

/// A repo at `dir` whose AGENTS.md says `rules`.
fn repo(rules: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join(".git")).unwrap();
    std::fs::write(d.path().join("AGENTS.md"), rules).unwrap();
    d
}

const RULES: &str = "Every pull request gets a review.\n";

fn ctx(dir: &Path, env: &[(&str, &str)]) -> Ctx {
    Ctx {
        env: env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<HashMap<_, _>>(),
        home: None,
        fallback_cwd: dir.to_path_buf(),
        now: 0,
    }
}

fn input(dir: &Path, command: &str) -> String {
    json!({"session_id": "s", "cwd": dir, "hook_event_name": "PreToolUse",
        "tool_name": "Bash", "tool_input": {"command": command}})
    .to_string()
}

fn hook(dir: &Path, command: &str, world: &Fake, env: &[(&str, &str)]) -> Run {
    run(&input(dir, command), &ctx(dir, env), world, false)
}

/// The log line's fields this hook sets.
fn line(r: &Run) -> Value {
    let e = r.entry.clone().unwrap();
    json!({"event": e.event, "reason": e.reason, "spoke": e.spoke, "silent": e.silent, "kind": e.kind})
}

const REPLY: &str = "gh pr comment 7 --body 'fixed'";

#[test]
fn unreviewed_fixes_are_refused_with_the_step_and_the_waiver() {
    let d = repo(RULES);
    let r = hook(d.path(), REPLY, &Fake::reviewed_on(&[OLD, NEWER]), &[]);
    let out: Value = serde_json::from_str(&r.stdout).unwrap();
    let specific = &out["hookSpecificOutput"];
    assert_eq!(specific["hookEventName"], "PreToolUse");
    assert_eq!(specific["permissionDecision"], "deny");
    let why = specific["permissionDecisionReason"].as_str().unwrap();
    for part in [
        "the head hhhhhhhhhhhh of https://github.com/o/r/pull/7",
        "after the review made on nnnnnnnnnnnn",
        &format!("base: \"{NEWER}\", delta: true, fullEvery: 0, depth: \"light\""),
        &format!("--base {NEWER} --delta --full-every 0 --depth light"),
        "(no `fresh`)",
        "on a clean tree (commit or stash first: a run over uncommitted changes does not count)",
        "CRAFT_REREVIEW_WAIVED=1",
    ] {
        assert!(why.contains(part), "{part} in {why}");
    }
    assert_eq!(why.matches("fresh").count(), 1, "fresh advised in {why}");
    assert_eq!(
        line(&r),
        json!({"event": "PreToolUse", "reason": REASON, "spoke": true, "silent": null, "kind": "refused"})
    );
}

#[test]
fn each_pass_is_silent_and_logged_by_its_decision() {
    let d = repo(RULES);
    for (world, command, kind) in [
        (
            Fake::reviewed_on(&[OLD]).read(HEAD),
            REPLY,
            "passed-reviewed",
        ),
        (Fake::reviewed_on(&[HEAD]), REPLY, "passed-no-fixes"),
        (Fake::reviewed_on(&[]), REPLY, "no-review"),
        (
            Fake::reviewed_on(&[OLD]),
            "CRAFT_REREVIEW_WAIVED=1 gh pr comment 7 -b ok",
            "waived",
        ),
    ] {
        let r = hook(d.path(), command, &world, &[]);
        assert_eq!(r.stdout, "", "{kind}");
        assert_eq!(
            line(&r),
            json!({"event": "PreToolUse", "reason": REASON, "spoke": false, "silent": kind, "kind": kind})
        );
    }
}

#[test]
fn a_check_it_could_not_make_is_one_line_for_the_human_never_a_refusal() {
    let d = repo(RULES);
    let mut world = Fake::reviewed_on(&[OLD]);
    world.pr = Err("gh is not found on PATH".into());
    let r = hook(d.path(), REPLY, &world, &[]);
    let out: Value = serde_json::from_str(&r.stdout).unwrap();
    assert_eq!(
        out,
        json!({"systemMessage": "craft: could not check this PR reply for a re-review of its fix commits: gh is not found on PATH."})
    );
    assert_eq!(line(&r)["kind"], "not-checked");
    assert_eq!(line(&r)["spoke"], true);
}

#[test]
fn off_switch_and_no_role_signs_are_silent_and_never_ask() {
    let mut world = Fake::reviewed_on(&[OLD]);
    world.pr = Err("asked".into());
    for (rules, env, why) in [
        (RULES, vec![("CRAFT_ROLE_HOOK", "0")], "off-env"),
        (
            "craft-role-hook: off\nEvery pull request.\n",
            vec![],
            "off-line",
        ),
        ("Build with cargo.\n", vec![], "nothing-declared"),
    ] {
        let d = repo(rules);
        let r = hook(d.path(), REPLY, &world, &env);
        assert_eq!(r.stdout, "", "{why}");
        assert_eq!(line(&r)["silent"], why);
        assert_eq!(line(&r)["kind"], Value::Null, "{why}: no decision made");
    }
}

#[test]
fn other_commands_and_tools_are_not_even_logged() {
    let d = repo(RULES);
    let world = Fake::reviewed_on(&[OLD]);
    for command in [
        "git push",
        "craft review post 2",
        "gh api repos/o/r/pulls/7/comments",
    ] {
        let r = hook(d.path(), command, &world, &[]);
        assert!(r.stdout.is_empty() && r.entry.is_none(), "{command}");
    }
    let edit = json!({"cwd": d.path(), "tool_name": "Write", "tool_input": {"command": REPLY}});
    assert!(
        run(&edit.to_string(), &ctx(d.path(), &[]), &world, false)
            .entry
            .is_none()
    );
    assert!(
        run("not json", &ctx(d.path(), &[]), &world, false)
            .entry
            .is_none()
    );
}

#[test]
fn under_opencode_its_own_project_agents_are_role_signs() {
    let d = repo("Build with cargo.\n");
    std::fs::create_dir_all(d.path().join(".opencode/agents")).unwrap();
    std::fs::write(d.path().join(".opencode/agents/dev.md"), "x").unwrap();
    let world = Fake::reviewed_on(&[OLD]);
    let input = json!({"cwd": d.path(), "tool_input": {"command": REPLY}}).to_string();
    let r = run(&input, &ctx(d.path(), &[]), &world, true);
    assert!(r.stdout.contains("\"deny\""), "{}", r.stdout);
    assert_eq!(r.entry.unwrap().harness, "opencode");
    assert!(
        hook(d.path(), REPLY, &world, &[]).stdout.is_empty(),
        "not a sign elsewhere"
    );
}
