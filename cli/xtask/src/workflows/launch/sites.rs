//! Every launch site in one engine, found by structure: a `workflow(…)` call, a call handed `workflow` to launch
//! through, `workflow` handed on any other way, and an agent-type property.

use std::collections::BTreeMap;

use tree_sitter::Node;

use super::handed::{handed_on, line_of};
use super::literal::{literal, written};
use super::tree::{args, calls, field, is_call, is_function_like, is_ident, named, text};
use super::{Known, Site, SiteKind};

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
    pub fn add(&mut self, kind: SiteKind, at: Node<'_>, problem: Option<String>) {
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
}
