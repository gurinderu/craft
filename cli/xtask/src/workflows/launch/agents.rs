//! The agent-type sites: a property setting the sandbox's `agentType` must name one of this plugin's agents under its
//! prefix — as a literal, or by a name bound once to one.

use tree_sitter::Node;

use super::SiteKind;
use super::literal::literal;
use super::pattern::{Ctx, context};
use super::sites::Walk;
use super::tree::{calls, field, text};

/// The keys that carry an agent type in the engines: the sandbox's `agentType`. A set, not a `…Agent` pattern, so
/// `userAgent` is no launch; a test holds it equal to the keys the shipped engines use.
pub const AGENT_KEYS: [&str; 1] = ["agentType"];
/// The one function an engine wraps a consumer repository's own agent type in (realm @nick/craft, node #295).
const CONSUMER_AGENT_MARK: &str = "consumerAgentType";

impl Walk<'_> {
    /// The agent-type key a property sets and the value it sets it to, `None` for a shorthand.
    pub fn agent_prop<'t>(&self, n: Node<'t>) -> Option<(String, Option<Node<'t>>)> {
        let assigns = || context(n) != Ctx::Binding;
        let (key, value) = match n.kind() {
            "pair" => (field(n, "key")?, field(n, "value")),
            "pair_pattern" if assigns() => (field(n, "key")?, field(n, "value")),
            "shorthand_property_identifier" => (n, None),
            "shorthand_property_identifier_pattern"
                if assigns()
                    && n.parent()
                        .is_none_or(|p| p.kind() != "object_assignment_pattern") =>
            {
                (n, None)
            }
            "object_assignment_pattern" if assigns() => (field(n, "left")?, None),
            _ => return None,
        };
        let name = match key.kind() {
            "string" => literal(key, self.src)?,
            "property_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern" => text(key, self.src).to_owned(),
            _ => return None,
        };
        AGENT_KEYS.contains(&name.as_str()).then_some((name, value))
    }

    pub fn agent_site(&mut self, key: &str, prop: Node<'_>, value: Option<Node<'_>>) {
        let Some(v) = value else {
            return self.add(
                SiteKind::Agent,
                prop,
                Some(format!(
                    "agent type '{key}' given in shorthand — write the agent's name where it is set"
                )),
            );
        };
        let read_of_another = v.kind() == "member_expression"
            && field(v, "property").is_some_and(|p| AGENT_KEYS.contains(&text(p, self.src)));
        if read_of_another || calls(v, self.src, CONSUMER_AGENT_MARK) {
            return;
        }
        let plugin = self.known.plugin.clone();
        let Some(named) = self.literal_of(v) else {
            let why = if v.kind() == "identifier" {
                format!(
                    "agent type '{key}' set by '{}', which is not bound once to a literal — bind it once to '{plugin}:<agent>'",
                    text(v, self.src)
                )
            } else {
                format!(
                    "agent type '{key}' set by an expression — write '{plugin}:<agent>' as a literal"
                )
            };
            return self.add(SiteKind::Agent, v, Some(why));
        };
        let agent = named
            .strip_prefix(&format!("{plugin}:"))
            .filter(|_| !plugin.is_empty());
        let problem = (!agent.is_some_and(|a| self.known.agents.contains(a))).then(|| {
            format!("agent type '{named}' is not '{plugin}:<agent>' for an agent this plugin ships — the installed plugin registers agents only under its prefix")
        });
        self.add(SiteKind::Agent, v, problem);
    }

    /// The text an agent type names: a literal's own, or the literal a name is bound to once in the script.
    fn literal_of(&self, v: Node<'_>) -> Option<String> {
        if let Some(text) = literal(v, self.src) {
            return Some(text);
        }
        let bound = (v.kind() == "identifier")
            .then(|| self.consts.get(text(v, self.src)))
            .flatten()?;
        match bound.as_slice() {
            [only] => only.clone(),
            _ => None,
        }
    }
}
