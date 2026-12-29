//! The names the review's plugin goes by in Claude Code (realm @nick/craft, node #924): what reads
//! a name or an installed copy takes both, whichever the plugin is installed under; what craft
//! writes is spelled where it is written ([`super::plan`]). `integrations/shared/plugin-names.mjs`
//! holds the same list for the JavaScript side.

/// The names, in the order an installed copy is looked for: under the last may lie an empty plugin.
pub const NAMES: [&str; 2] = ["craft-review", "craft"];

/// `name` without the plugin's prefix (`review` of `craft:review`); `None` when it is under none.
#[must_use]
pub fn unprefixed(name: &str) -> Option<&str> {
    NAMES
        .iter()
        .find_map(|plugin| name.strip_prefix(plugin)?.strip_prefix(':'))
}

/// Where Claude Code keeps the plugin's installed `version`, relative to its configuration
/// directory, under each name in order: in the marketplace `craft`'s part of its cache, a layout
/// that is the harness's (realm @nick/craft, node #48).
pub fn installed(version: &str) -> impl Iterator<Item = String> {
    NAMES
        .map(|plugin| format!("plugins/cache/craft/{plugin}/{version}"))
        .into_iter()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{NAMES, installed};

    fn read(rel: &str) -> String {
        let path = format!("{}/../../../integrations/{rel}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    #[test]
    fn the_javascript_side_holds_the_same_names_in_the_same_order() {
        let list = NAMES.map(|n| format!("'{n}'")).join(", ");
        let js = read("shared/plugin-names.mjs");
        assert!(js.contains(&format!("PLUGIN_NAMES = [{list}]")), "{js}");
    }

    #[test]
    fn installed_paths_are_review_then_legacy_for_the_requested_version() {
        let paths: Vec<_> = installed("1.2.3").map(PathBuf::from).collect();
        assert_eq!(
            paths,
            [
                PathBuf::from("plugins/cache/craft/craft-review/1.2.3"),
                PathBuf::from("plugins/cache/craft/craft/1.2.3"),
            ]
        );
    }

    #[test]
    fn each_agent_body_that_looks_for_the_installed_copy_looks_under_every_name() {
        let places: Vec<_> = installed("<version>")
            .map(|at| format!("`${{CLAUDE_CONFIG_DIR:-$HOME/.claude}}/{at}/`"))
            .collect();
        for agent in [
            "nix-reviewer",
            "rust-architecture-reviewer",
            "rust-miri",
            "rust-reviewer",
            "rust-security-scanner",
        ] {
            let body = read(&format!("claude-code/agents/{agent}.md"));
            let at: Vec<_> = places
                .iter()
                .filter_map(|p| body.find(p.as_str()))
                .collect();
            assert_eq!(at.len(), places.len(), "{agent} looks under {places:?}");
            assert!(at.is_sorted(), "{agent}: in that order");
        }
    }
}
