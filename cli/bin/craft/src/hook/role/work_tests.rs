use super::craft_agent;

#[test]
fn every_agent_craft_ships_is_its_own_by_bare_and_namespaced_name() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../integrations");
    for dir in ["claude-code/agents", "opencode/agents"] {
        for e in std::fs::read_dir(format!("{root}/{dir}")).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            let Some(name) = name.strip_suffix(".md") else {
                continue;
            };
            assert!(craft_agent(name), "{name}");
            for plugin in ["craft", "craft-review"] {
                assert!(craft_agent(&format!("{plugin}:{name}")), "{plugin}:{name}");
            }
        }
    }
    for other in [
        "general-purpose",
        "dev",
        "reviewer",
        "rust-reviewer-2",
        "",
        "my-craft-review:rust-reviewer",
        "my-craft:rust-reviewer",
        "craft-reviewer:rust-reviewer",
        "craft-review-x:rust-reviewer",
        "craft-review",
        // It ships no agent.
        "craft-developer:dev",
    ] {
        assert!(!craft_agent(other), "{other}");
    }
}
