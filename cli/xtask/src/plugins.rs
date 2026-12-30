//! The plugins craft ships under, the one place xtask names them (realm @nick/craft, node #924): today's one plugin,
//! and the two it splits into. A name written before a `:`, or before craft's marketplace in an install command, is
//! read as craft's own only when it is one of these.

/// Today's one plugin, holding every skill, agent and workflow.
pub const WHOLE: &str = "craft";
/// The plugin that carries every workflow and agent, and the skills marked `review` or `both`.
pub const REVIEW: &str = "craft-review";
/// The plugin that carries the skills marked `developer` or `both`, and nothing to launch.
pub const DEVELOPER: &str = "craft-developer";

/// The name both of craft's marketplaces carry, which an install command writes after the plugin's: `craft@craft`.
pub const MARKETPLACE: &str = "craft";

pub const PLUGINS: [&str; 3] = [WHOLE, REVIEW, DEVELOPER];

/// The names as one regular expression's alternatives, to stand in a group.
pub fn alternatives() -> String {
    PLUGINS.join("|")
}

/// `name` without one of the plugins' prefixes, itself when it carries none.
pub fn unprefixed(name: &str) -> &str {
    name.split_once(':')
        .filter(|(plugin, _)| PLUGINS.contains(plugin))
        .map_or(name, |(_, slug)| slug)
}
