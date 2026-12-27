//! The prose half of the launch-name check (realm @nick/craft, node #83): a skill or agent body that tells the model to
//! launch one of this plugin's workflows or agents must name it as the harness registers it, under the plugin prefix.
//! Any of the plugins' prefixes counts (`crate::plugins`): which of them carries the id is the references' check
//! (`super::carriers`), which reads the same bodies. The engine half is `crate::workflows::launch`, run by check-workflows.

use std::collections::BTreeSet;

use regex::Regex;

use crate::js;
use crate::plugins::PLUGINS;

/// What a launch may name: the plugin's name and the ids it ships.
pub struct Known {
    pub plugin: String,
    pub workflows: BTreeSet<String>,
    pub agents: BTreeSet<String>,
}

/// One place a body names a workflow or agent of this plugin to launch.
#[derive(Debug, PartialEq, Eq)]
pub struct Site {
    /// 1-based.
    pub line: usize,
    /// Byte offsets in the body of the code span that names it.
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// Why it is wrong, `None` when it is named with the prefix.
    pub problem: Option<String>,
}

pub fn prose_pattern() -> Result<Regex, regex::Error> {
    let s = js::SPACE;
    Regex::new(&format!(
        r"`(?:([a-z][a-z0-9-]*):)?([a-z][a-z0-9-]*)`\)?{s}+(workflow|agent)s?(?-u:\b)"
    ))
}

/// Every place `text` names one of `known`'s workflows or agents as the thing to launch: a code-spanned id followed
/// by "workflow" or "agent". Unprefixed, it is a problem; another plugin's prefix is not craft's id at all.
pub fn prose_sites(pattern: &Regex, text: &str, known: &Known) -> Vec<Site> {
    let mut sites = Vec::new();
    for m in pattern.captures_iter(text) {
        let (Some(whole), Some(name), Some(word)) = (m.get(0), m.get(2), m.get(3)) else {
            continue;
        };
        let prefix = m.get(1).map(|p| p.as_str());
        let (name, kind) = (name.as_str(), word.as_str());
        if prefix.is_some_and(|p| !PLUGINS.contains(&p)) {
            continue;
        }
        let ids = if kind == "workflow" {
            &known.workflows
        } else {
            &known.agents
        };
        if !ids.contains(name) {
            continue;
        }
        let span_len = whole
            .as_str()
            .get(1..)
            .and_then(|rest| rest.find('`'))
            .map_or(0, |i| i + 2);
        let start = whole.start();
        let before = text.get(..start).unwrap_or_default();
        sites.push(Site {
            line: before.matches('\n').count() + 1,
            start,
            end: start + span_len,
            text: whole.as_str().get(..span_len).unwrap_or_default().to_owned(),
            problem: prefix.is_none().then(|| {
                format!(
                    "`{name}` {kind} named without the plugin prefix — the harness registers it only as `{}:{name}`",
                    known.plugin
                )
            }),
        });
    }
    sites
}
