//! The agent-type keys the check reads are the engines' own, and the service agent is bound once to the agent it ships.

use std::collections::BTreeSet;

use regex::Regex;
use tree_sitter::Parser;

use super::super::launch::{AGENT_KEYS, known, literal, literal_bindings, named, sites};
use super::launch::{engines, root};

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
        // A name bound once to a literal is that literal, as the check reads it (`SERVICE_AGENT_TYPE`).
        let bound = literal_bindings(tree.root_node(), &src);
        let named_by = |v: tree_sitter::Node<'_>| {
            literal(v, &src).or_else(|| match bound.get(src.get(v.byte_range())?)?.as_slice() {
                [Some(only)] if v.kind() == "identifier" => Some(only.clone()),
                _ => None,
            })
        };
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            stack.extend(named(n));
            let (Some(key), Some(value)) =
                (n.child_by_field_name("key"), n.child_by_field_name("value"))
            else {
                continue;
            };
            let names_agent = named_by(value).and_then(|v| {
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
