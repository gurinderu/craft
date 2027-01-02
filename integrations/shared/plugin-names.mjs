// The names the review's plugin goes by in Claude Code (realm @nick/craft, node #924): what reads a name or an installed
// copy takes both, whichever the plugin is installed under. The Rust side's list, held to this one by its test, is
// cli/crates/craft-step/src/claude/plugin.rs.

/** In the order an installed copy is looked for: under the last may lie an empty plugin. */
export const PLUGIN_NAMES = ['craft-review', 'craft']
