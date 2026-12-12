use std::collections::HashMap;
use std::fs;

use serde_json::json;

use super::super::{Ctx, text_opencode};
use super::message;

/// A repo with a declared role, a home with no hook log, and the context a hook run is given.
fn repo() -> (tempfile::TempDir, tempfile::TempDir, Ctx) {
    let root = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join(".git")).unwrap();
    fs::create_dir_all(root.path().join(".claude/agents")).unwrap();
    fs::write(root.path().join(".claude/agents/dev.md"), "").unwrap();
    let ctx = Ctx {
        env: HashMap::new(),
        home: Some(home.path().to_path_buf()),
        fallback_cwd: root.path().to_path_buf(),
        now: 0,
    };
    (root, home, ctx)
}

fn asked(agent: Option<&str>) -> String {
    let mut input = json!({ "prompt": "review the branch", "session": "s1" });
    if let Some(agent) = agent {
        input["agent"] = json!(agent);
    }
    input.to_string()
}

/// A task the binary runs as its own top-level session hears nothing and leaves no log line
/// (realm @nick/craft, node #940).
#[test]
fn a_main_session_of_crafts_own_agent_is_silent_and_unlogged() {
    let (_root, _home, ctx) = repo();
    for agent in [
        "review-task",
        "memory-recall",
        "rust-reviewer",
        "craft:engine-service",
    ] {
        let run = message(&asked(Some(agent)), &ctx);
        assert_eq!(run.stdout, "", "{agent}");
        assert!(run.entry.is_none(), "{agent}");
    }
}

/// A person's session speaks as before, whatever agent it names, and its line names no agent:
/// a subagent's test of whether its parent heard the lines reads a line with none.
#[test]
fn a_main_session_of_another_agent_or_none_speaks_as_before() {
    let (_root, _home, ctx) = repo();
    for agent in [Some("build"), Some(""), None] {
        let run = message(&asked(agent), &ctx);
        assert_eq!(run.stdout, text_opencode::prompt(), "{agent:?}");
        let entry = run.entry.expect("logged");
        assert!(entry.spoke, "{agent:?}");
        assert_eq!(entry.session, "s1");
        assert_eq!(entry.agent, None, "{agent:?}");
    }
}
