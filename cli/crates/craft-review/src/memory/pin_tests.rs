use super::*;
use crate::memory::Memory;

fn root_with(file: &str, text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(file), text).unwrap();
    dir
}

/// The recall's prompt for one path, naming `pin`.
fn prompt(pin: Option<&Pinned>) -> String {
    Memory::recall_ask(&["src/a.rs".to_owned()], "v1", pin)
        .unwrap()
        .0
        .prompt
}

#[test]
fn a_pin_given_only_by_the_environment_is_named_in_the_recall_prompt() {
    let bare = tempfile::tempdir().unwrap();
    let pin = pinned(Some("mcp iskron @nick/craft"), bare.path()).expect("pinned");
    assert_eq!(pin.from, ENV);
    let said = prompt(Some(&pin));
    assert!(
        said.contains("Backend: the project pins `mcp iskron @nick/craft` (CRAFT_MEMORY)")
            && said.contains("use exactly that backend"),
        "{said}"
    );
}

#[test]
fn the_environment_overrides_the_file_and_the_prompt_names_the_environments_backend() {
    let root = root_with("AGENTS.md", "craft-memory: mcp iskron @nick/craft\n");
    let pin = pinned(Some("harness"), root.path()).expect("pinned");
    assert_eq!((pin.value.as_str(), pin.from.as_str()), ("harness", ENV));
    assert!(!pin.mcp());
    let said = prompt(Some(&pin));
    assert!(
        said.contains("the project pins `harness` (CRAFT_MEMORY)"),
        "{said}"
    );
    assert!(!said.contains("pins `mcp iskron"), "{said}");
    let file = pinned(None, root.path()).expect("pinned");
    assert_eq!(file.from, "the craft-memory line in AGENTS.md");
    assert!(file.mcp());
}

#[test]
fn no_pin_says_none_is_pinned_and_the_order_starts_after_it() {
    assert_eq!(pinned(None, tempfile::tempdir().unwrap().path()), None);
    let said = prompt(None);
    assert!(
        said.contains("Backend: no explicit setting is pinned")
            && !said.contains("the project pins"),
        "{said}"
    );
}

#[test]
fn the_prompt_names_the_memory_skill_as_each_host_registers_it() {
    let said = prompt(None);
    assert!(
        said.contains(
            "`craft:memory` on Claude Code, `memory` where skills are unprefixed (OpenCode)"
        ),
        "{said}"
    );
}
