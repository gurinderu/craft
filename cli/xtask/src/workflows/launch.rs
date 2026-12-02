//! Which name a launch reaches the harness under (realm @nick/craft, node #83): the installed plugin registers its
//! engines and agents only under the plugin prefix (`craft:review`, `craft:rust-reviewer`), and the Workflow tool
//! resolves a name by exact match, so a launch by the bare name is refused. This is the engine half, read from each
//! shipped script's syntax tree; the prose half is `crate::skills::launch`.

use std::io;
use std::path::Path;

use regex::Regex;
use tree_sitter::Parser;

use crate::js;
use crate::skills::inventory;
pub use crate::skills::launch::Known;

mod agents;
mod bindings;
mod handed;
mod literal;
mod pattern;
mod sites;
mod tree;

#[cfg(test)]
pub use agents::AGENT_KEYS;
#[cfg(test)]
pub use bindings::literal_bindings;
#[cfg(test)]
pub use literal::literal;
#[cfg(test)]
pub use tree::named;

/// The sandbox's wrapper, as the syntax check compiles a script; `export const meta` loses only its keyword (same
/// length), so offsets past the head are offsets in the script, and the head line makes its lines 1-based.
const HEAD: &str = "async function __wf() {\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SiteKind {
    Workflow,
    Launcher,
    Agent,
}

/// One launch: where its name is written (byte offsets in the script, so a test can break one site at a time), and
/// why that name does not reach the harness, `None` when it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub kind: SiteKind,
    /// 1-based in the script.
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub problem: Option<String>,
}

/// The plugin's name and the ids it ships, read from the checkout.
pub fn known(root: &Path) -> io::Result<Known> {
    let meta_name = Regex::new(&format!(r"name:{}*'([a-z][a-z0-9-]*)'", js::SPACE))
        .map_err(io::Error::other)?;
    let workflows = inventory::workflow_names(&root.join(super::DIR), &meta_name)?;
    let agents = match inventory::names(&root.join("integrations/claude-code/agents"), ".md", true)
    {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        found => found?,
    };
    Ok(Known {
        plugin: inventory::plugin_name(root),
        workflows: workflows.into_iter().collect(),
        agents: agents.into_iter().collect(),
    })
}

/// Every launch site in one script, or why its syntax tree could not be read whole — a site in the part it could not
/// read would go unseen.
pub fn sites(src: &str, known: &Known) -> Result<Vec<Site>, String> {
    let text = format!(
        "{HEAD}{}\n}}\n",
        super::unexport_meta(src, "       const meta")
    );
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_javascript::LANGUAGE.into())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(&text, None)
        .ok_or("the parser returned no tree")?;
    let root = tree.root_node();
    if root.has_error() {
        return Err("its syntax tree has an error, so a launch in it could go unread".to_owned());
    }
    let mut walk = sites::Walk {
        src: &text,
        head: HEAD.len(),
        known,
        consts: bindings::literal_bindings(root, &text),
        sites: Vec::new(),
    };
    walk.visit(root);
    Ok(walk.sites)
}

/// Every launch in the engines as gate lines, and how many sites were read. No site at all is a problem itself: a
/// check that found nothing to check has not passed (an aliased `workflow` once hid every launch).
pub fn problems(engines: &[(String, String)], known: &Known) -> (usize, Vec<String>) {
    let mut seen = 0;
    let mut problems = Vec::new();
    for (f, src) in engines {
        match sites(src, known) {
            Ok(found) => {
                seen += found.len();
                problems.extend(
                    found
                        .into_iter()
                        .filter_map(|s| s.problem.map(|p| format!("{f}:{} :: {p}", s.line))),
                );
            }
            Err(why) => problems.push(format!("{f} :: {why}")),
        }
    }
    if seen == 0 {
        problems.push("no launch site found in any engine — the launch-name check read nothing, so it cannot pass".to_owned());
    }
    (seen, problems)
}
