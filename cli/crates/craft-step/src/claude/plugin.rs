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

#[cfg(test)]
mod tests {
    use super::NAMES;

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
}
