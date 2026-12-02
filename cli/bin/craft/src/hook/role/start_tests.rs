use super::*;

#[test]
fn no_host_is_told_to_run_the_retired_develop_skill() {
    for who in [Harness::ClaudeCode, Harness::OpenCode, Harness::Codex] {
        let text = role_text(&["AGENTS.md".to_owned()], who);
        assert!(!text.contains("craft:develop"), "{text}");
        assert!(text.contains("craft:addressing-findings"), "{text}");
    }
}
