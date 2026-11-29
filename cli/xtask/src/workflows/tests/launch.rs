//! Launch names checked by structure on the shipped engines, each real site falsified on its own (realm @nick/craft,
//! #83): the sites come from parsing the engines, not from a list, and every one, broken alone, must turn red at its
//! own line — one break per loop would let a site the check misses hide.

use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;
use tree_sitter::Parser;

use super::super::launch::{
    AGENT_KEYS, Known, Site, SiteKind, known, literal, named, problems, sites,
};
use crate::js;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn engines() -> Vec<(String, String)> {
    let dir = root().join("integrations/claude-code/workflows");
    crate::skills::inventory::names(&dir, ".js", false)
        .unwrap()
        .into_iter()
        .map(|f| (f.clone(), js::read(&dir.join(&f)).unwrap()))
        .collect()
}

fn splice(src: &str, start: usize, end: usize, text: &str) -> String {
    format!(
        "{}{text}{}",
        src.get(..start).unwrap(),
        src.get(end..).unwrap()
    )
}

/// The break a site's own mistake looks like: the prefix dropped, or for a launcher (which qualifies the bare name
/// itself) written twice; a name bound to the agent's literal broken at its use; a fallback through the qualified
/// launch it falls back from.
fn break_site(src: &str, s: &Site, known: &Known) -> String {
    let prefix = format!("{}:", known.plugin);
    let ident = s
        .text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if ident {
        return splice(src, s.start, s.end, "'engine-service'");
    }
    if s.kind == SiteKind::Launcher {
        return splice(
            src,
            s.start,
            s.end,
            &format!("'{prefix}{}'", s.text.get(1..s.text.len() - 1).unwrap()),
        );
    }
    if s.text.contains(&prefix) {
        return splice(src, s.start, s.end, &s.text.replacen(&prefix, "", 1));
    }
    let before = src
        .get(..s.start)
        .unwrap()
        .rfind(&format!("`{prefix}${{"))
        .expect("a fallback has a qualified launch before it");
    splice(src, before + 1, before + 1 + prefix.len(), "")
}

#[test]
fn the_shipped_engines_launch_only_under_the_prefix_and_every_engine_that_launches_is_seen() {
    let known = known(&root()).unwrap();
    let mut kinds = BTreeSet::new();
    for (f, src) in engines() {
        let found = sites(&src, &known).unwrap();
        let wrong: Vec<&Site> = found.iter().filter(|s| s.problem.is_some()).collect();
        assert!(wrong.is_empty(), "{f}: {wrong:?}");
        let code: String = src
            .lines()
            .map(|l| l.split("//").next().unwrap_or_default())
            .collect();
        if code.contains("workflow(") || code.contains("agentType") {
            assert!(!found.is_empty(), "{f} launches but no site was found");
        }
        kinds.extend(found.iter().map(|s| s.kind));
    }
    assert!(
        kinds.contains(&SiteKind::Launcher) && kinds.contains(&SiteKind::Agent),
        "{kinds:?}"
    );
    assert_eq!(problems(&engines(), &known).1, Vec::<String>::new());
}

#[test]
fn each_engine_launch_site_broken_alone_is_red_at_its_own_line() {
    let known = known(&root()).unwrap();
    let mut n = 0;
    for (f, src) in engines() {
        for s in sites(&src, &known).unwrap() {
            let red = sites(&break_site(&src, &s, &known), &known).unwrap();
            assert!(
                red.iter().any(|r| r.line == s.line && r.problem.is_some()),
                "{f}:{} ({:?} {}) broken stays green",
                s.line,
                s.kind,
                s.text
            );
            n += 1;
        }
    }
    assert!(n >= 10, "only {n} engine sites falsified");
}

#[test]
fn every_engine_property_naming_a_plugin_agent_is_an_agent_type_key_the_check_reads() {
    let known = known(&root()).unwrap();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_javascript::LANGUAGE.into())
        .unwrap();
    let mut used = BTreeSet::new();
    for (_, src) in engines() {
        let tree = parser.parse(&src, None).unwrap();
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            stack.extend(named(n));
            let (Some(key), Some(value)) =
                (n.child_by_field_name("key"), n.child_by_field_name("value"))
            else {
                continue;
            };
            let names_agent = literal(value, &src).and_then(|v| {
                v.strip_prefix(&format!("{}:", known.plugin))
                    .map(|a| known.agents.contains(a))
            });
            if n.kind() == "pair" && names_agent == Some(true) {
                let key = literal(key, &src)
                    .unwrap_or_else(|| src.get(key.byte_range()).unwrap().to_owned());
                used.insert(key);
            }
        }
    }
    assert!(!used.is_empty(), "premise: the engines name plugin agents");
    assert_eq!(
        used,
        AGENT_KEYS
            .iter()
            .map(|k| (*k).to_owned())
            .collect::<BTreeSet<_>>()
    );
}

#[test]
fn the_service_agent_type_is_bound_once_in_each_engine_that_uses_it() {
    let known = known(&root()).unwrap();
    let bound = Regex::new(r#"SERVICE_AGENT_TYPE\s*=\s*"craft:engine-service""#).unwrap();
    let users: Vec<(String, String)> = engines()
        .into_iter()
        .filter(|(_, s)| bound.is_match(s))
        .collect();
    assert!(users.len() >= 2, "premise: the engines bind it");
    for (f, src) in users {
        assert!(
            sites(&src, &known)
                .unwrap()
                .iter()
                .any(|s| s.text == "SERVICE_AGENT_TYPE"),
            "{f} launches through it"
        );
        for broken in [
            "SERVICE_AGENT_TYPE = \"Explore\"",
            "SERVICE_AGENT_TYPE = someName",
        ] {
            let red = sites(&bound.replace(&src, broken), &known).unwrap();
            assert!(
                red.iter().any(|s| s.problem.is_some()),
                "{f}: {broken} is refused"
            );
        }
    }
}
