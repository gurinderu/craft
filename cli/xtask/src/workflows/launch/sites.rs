//! Every launch site in one engine, found by structure: a `workflow(…)` call, a call handed `workflow` to launch
//! through, `workflow` handed on any other way, and an agent-type property.

use std::collections::BTreeMap;

use tree_sitter::Node;

use super::tree::{
    Ctx, args, calls, context, field, is_call, is_function_like, is_ident, literal, named, same,
    text, written,
};
use super::{Known, Site, SiteKind};

/// The keys that carry an agent type in the engines: the sandbox's `agentType`. A set, not a `…Agent` pattern, so
/// `userAgent` is no launch; a test holds it equal to the keys the shipped engines use.
pub const AGENT_KEYS: [&str; 1] = ["agentType"];
/// The one function an engine wraps a consumer repository's own agent type in (realm @nick/craft, node #295).
const CONSUMER_AGENT_MARK: &str = "consumerAgentType";
const WORKFLOW: &str = "workflow";

pub struct Walk<'a> {
    pub src: &'a str,
    /// How far the script's own text starts into `src`.
    pub head: usize,
    pub known: &'a Known,
    pub consts: BTreeMap<String, Vec<Option<String>>>,
    pub sites: Vec<Site>,
}

impl Walk<'_> {
    fn add(&mut self, kind: SiteKind, at: Node<'_>, problem: Option<String>) {
        self.sites.push(Site {
            kind,
            line: line_of(self.src, at.start_byte()),
            start: at.start_byte().saturating_sub(self.head),
            end: at.end_byte().saturating_sub(self.head),
            text: text(at, self.src).to_owned(),
            problem,
        });
    }

    pub fn visit(&mut self, root: Node<'_>) {
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            if is_call(n) {
                self.call_site(n);
            } else if let Some((key, value)) = self.agent_prop(n) {
                self.agent_site(&key, n, value);
            }
            if text(n, self.src) == WORKFLOW && handed_on(n) {
                let why = "`workflow` handed on by alias or inside an object — the launch it makes cannot be read; call workflow(…) or hand `workflow` to a launcher as a call argument";
                self.add(SiteKind::Workflow, n, Some(why.to_owned()));
            }
            stack.extend(named(n).into_iter().rev());
        }
    }

    fn qualified(&self, e: Node<'_>) -> bool {
        let plugin = &self.known.plugin;
        !plugin.is_empty()
            && written(e, self.src).is_some_and(|w| w.starts_with(&format!("{plugin}:")))
    }

    fn call_site(&mut self, call: Node<'_>) {
        if calls(call, self.src, WORKFLOW) {
            return self.workflow_site(call);
        }
        let given = args(call);
        let Some(i) = given.iter().position(|a| is_ident(*a, self.src, WORKFLOW)) else {
            return;
        };
        let Some(name) = given.get(i + 1).copied() else {
            let why =
                "a call handed `workflow` names no engine after it — the launch cannot be read";
            return self.add(SiteKind::Launcher, call, Some(why.to_owned()));
        };
        let problem = match literal(name, self.src) {
            None => Some("a call handed `workflow` names its engine by an expression — write the engine's name as a literal".to_owned()),
            Some(n) if self.known.workflows.contains(&n) => None,
            Some(n) => Some(format!("a call handed `workflow` names '{n}', which is no workflow's meta.name — the launcher takes the bare name and qualifies it itself")),
        };
        self.add(SiteKind::Launcher, name, problem);
    }

    fn workflow_site(&mut self, call: Node<'_>) {
        let plugin = self.known.plugin.clone();
        let Some(first) = args(call).first().copied() else {
            return self.add(
                SiteKind::Workflow,
                call,
                Some("workflow() called with no name".to_owned()),
            );
        };
        if self.qualified(first) {
            let tail = literal(first, self.src).map(|t| {
                t.chars()
                    .skip(plugin.chars().count() + 1)
                    .collect::<String>()
            });
            let problem = tail
                .filter(|t| !self.known.workflows.contains(t))
                .map(|t| format!("workflow('{plugin}:{t}') names no workflow this plugin ships"));
            return self.add(SiteKind::Workflow, first, problem);
        }
        let problem = (!self.in_qualified_fallback(call)).then(|| {
            format!("workflow({}) launches without the `{plugin}:` prefix — the installed plugin registers engines only as {plugin}:<name>", text(first, self.src))
        });
        self.add(SiteKind::Workflow, first, problem);
    }

    /// A bare launch is allowed only as the fallback: inside the `catch` of a `try` that first launched the
    /// qualified name, within the same function.
    fn in_qualified_fallback(&self, call: Node<'_>) -> bool {
        let mut at = call.parent();
        while let Some(p) = at.filter(|p| !is_function_like(*p)) {
            let try_block = p
                .parent()
                .filter(|t| p.kind() == "catch_clause" && t.kind() == "try_statement")
                .and_then(|t| field(t, "body"));
            if try_block.is_some_and(|b| self.launches_qualified(b)) {
                return true;
            }
            at = p.parent();
        }
        false
    }

    fn launches_qualified(&self, block: Node<'_>) -> bool {
        let mut stack = vec![block];
        while let Some(n) = stack.pop() {
            let first = calls(n, self.src, WORKFLOW)
                .then(|| args(n).first().copied())
                .flatten();
            if first.is_some_and(|f| self.qualified(f)) {
                return true;
            }
            stack.extend(named(n));
        }
        false
    }

    /// The agent-type key a property sets and the value it sets it to, `None` for a shorthand.
    fn agent_prop<'t>(&self, n: Node<'t>) -> Option<(String, Option<Node<'t>>)> {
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

    fn agent_site(&mut self, key: &str, prop: Node<'_>, value: Option<Node<'_>>) {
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

/// `workflow` used as a value other than a call's callee or argument is a launch this reader cannot follow; a
/// declaration or property name that merely spells the word is no use.
fn handed_on(n: Node<'_>) -> bool {
    let parent = n.parent();
    let kind = parent.map(|p| p.kind());
    match n.kind() {
        "identifier" => {
            let Some(p) = parent else { return true };
            let callee = is_call(p) && same(n, field(p, "function"));
            let argument = p.kind() == "arguments" && p.parent().is_some_and(is_call);
            let declared = matches!(
                p.kind(),
                "function_declaration" | "generator_function_declaration"
            ) && same(n, field(p, "name"));
            !(callee || argument || declared || context(n) == Ctx::Binding)
        }
        "shorthand_property_identifier" | "statement_identifier" => true,
        "shorthand_property_identifier_pattern" => context(n) != Ctx::Binding,
        "property_identifier" => match kind {
            Some("member_expression" | "pair") => false,
            Some("pair_pattern") => parent.is_some_and(|p| context(p) == Ctx::Binding),
            _ => true,
        },
        _ => false,
    }
}

/// The 1-based line of `at` past the wrapper's head line: line breaks counted as TypeScript counts them.
fn line_of(src: &str, at: usize) -> usize {
    let before = src.get(..at).unwrap_or_default();
    let crlf = before.matches("\r\n").count();
    before
        .chars()
        .filter(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        .count()
        - crlf
}
