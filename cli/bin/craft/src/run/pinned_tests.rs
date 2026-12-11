use std::path::{Path, PathBuf};

use super::*;
use crate::run::models::thinking_table;

fn host(kind: HostKind) -> Host {
    Host {
        kind,
        models: std::iter::empty().collect(),
        thinking: thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        delegate: None,
    }
}

fn repo_with(file: &str, text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(file), text).unwrap();
    dir
}

const PINNED: &str = "# Rules\n\ncraft-memory: mcp iskron @nick/craft\n";

fn opencode(agents: Option<&[&str]>) -> Host {
    let mut h = host(HostKind::OpenCode);
    h.agents = agents.map(|l| l.iter().map(|a| (*a).to_owned()).collect());
    h
}

#[test]
fn the_pin_is_read_from_the_env_then_agents_md_then_claude_md() {
    let agents = repo_with("AGENTS.md", PINNED);
    std::fs::write(agents.path().join("CLAUDE.md"), "craft-memory: repo\n").unwrap();
    let got = pinned(None, agents.path()).unwrap();
    assert_eq!(
        (got.value.as_str(), got.from.as_str()),
        (
            "mcp iskron @nick/craft",
            "the craft-memory line in AGENTS.md"
        )
    );
    let env = pinned(Some(" harness "), agents.path()).unwrap();
    assert_eq!(
        (env.value.as_str(), env.from.as_str()),
        ("harness", "CRAFT_MEMORY")
    );
    assert_eq!(
        pinned(Some(""), agents.path()).unwrap().value,
        "mcp iskron @nick/craft"
    );
    let claude = repo_with("CLAUDE.md", "  craft-memory:   mcp  \n");
    let got = pinned(None, claude.path()).unwrap();
    assert_eq!(
        (got.value.as_str(), got.from.as_str()),
        ("mcp", "the craft-memory line in CLAUDE.md")
    );
    assert_eq!(pinned(None, tempfile::tempdir().unwrap().path()), None);
}

#[test]
fn only_mcp_with_at_most_a_server_and_a_store_pins_an_mcp_store() {
    let pin = |v: &str| Pinned {
        value: v.into(),
        from: String::new(),
    };
    assert!(pin("mcp").mcp());
    assert!(pin("mcp iskron @nick/craft").mcp());
    assert!(!pin("mcp a b c").mcp());
    assert!(!pin("harness").mcp());
    assert!(!pin("mcpx").mcp());
    assert!(!pin("").mcp());
}

#[test]
fn a_start_on_a_host_without_the_store_s_tools_and_no_memory_given_is_refused() {
    let repo = repo_with("AGENTS.md", PINNED);
    for (h, why) in [
        (host(HostKind::Pi), "pi runs each task with no MCP server"),
        (
            host(HostKind::Codex),
            "a `codex exec` task is not known to reach",
        ),
        (
            opencode(Some(&["review-task"])),
            "does not list craft's `memory-recall` agent",
        ),
    ] {
        let said = refusal(&h, repo.path(), None, false).expect("refused");
        assert!(said.contains(why), "{said}");
        assert!(
            said.starts_with("the project's memory is pinned to `mcp iskron @nick/craft` (the craft-memory line in AGENTS.md)"),
            "{said}"
        );
        assert!(
            said.contains("--prior-decisions <file> --no-recall"),
            "{said}"
        );
        assert_eq!(
            said.contains("install craft's `memory-recall` agent"),
            h.kind == HostKind::OpenCode,
            "{said}"
        );
    }
}

#[test]
fn memory_given_a_reachable_store_or_no_mcp_pin_is_not_refused() {
    let repo = repo_with("AGENTS.md", PINNED);
    let pi = host(HostKind::Pi);
    assert_eq!(refusal(&pi, repo.path(), None, true), None, "memory given");
    for h in [
        opencode(Some(&["review-task", "memory-recall"])),
        opencode(None),
    ] {
        assert_eq!(
            refusal(&h, repo.path(), None, false),
            None,
            "{:?}",
            h.agents
        );
    }
    assert_eq!(
        refusal(&pi, repo.path(), Some("repo"), false),
        None,
        "env pins repo"
    );
    let bare = tempfile::tempdir().unwrap();
    let bare: &Path = bare.path();
    assert_eq!(refusal(&pi, bare, None, false), None, "nothing pinned");
}
