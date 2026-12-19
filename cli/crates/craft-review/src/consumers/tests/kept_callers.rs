//! Caching and reusing non-empty graph callers (`Asked.callers`, `truncated`, `unasked`) through
//! `kept::answered` (realm @nick/craft, node #89).

use super::kept::{Scratch, kept_files};
use crate::cancel::Cancel;
use crate::consumers::Consumers;
use crate::consumers::answer::Answer;
use crate::consumers::cbm::{Asked, Caller};
use crate::consumers::kept::{answered, key};

#[test]
fn non_empty_graph_callers_are_kept_and_reused_whole() {
    let s = Scratch::new(false);
    let diff = crate::git::read_diff(&s.repo, Some("base"), None).unwrap();
    let walk = crate::consumers::graph::walk(&s.graph.tool);
    let k = key(&s.repo, &diff, (&s.graph.tool, walk), &[], false).unwrap();
    let asked = Asked {
        callers: vec![Caller {
            symbol: "k8s_rule_to_api".into(),
            defined_in: "src/lib.rs".into(),
            file: "src/uses.rs".into(),
            start: 1,
            end: 5,
            line: Some(4),
        }],
        truncated: vec!["k8s_rule_to_api".into()],
        unasked: vec!["twice (time bound)".into()],
        failed: None,
    };
    let expected = Answer {
        indexed: true,
        callers: Some(asked.clone()),
        head: diff.head,
        ..Answer::default()
    };
    let dir = s.kept();
    let cancel = Cancel::default();

    let (first, word) = answered(Some((&k, &dir)), || (expected.clone(), true), &cancel);
    assert_eq!(first, expected);
    assert!(word.is_empty());
    assert_eq!(kept_files(&dir).len(), 1);

    let (reused, word) = answered(
        Some((&k, &dir)),
        || panic!("graph asked again for a kept callers answer"),
        &cancel,
    );
    assert!(reused.indexed);
    assert_eq!(reused.callers.as_ref(), Some(&asked));
    assert!(word.starts_with("not asked again"), "{word}");
    assert!(
        word.contains("partial as that run left it"),
        "unasked callers did not mark reused answer partial: {word}"
    );

    let mut out = Consumers::default();
    reused.into_list(&mut out);
    assert!(out.graph_indexed);
    assert_eq!(out.graph_truncated, asked.truncated);
    assert_eq!(out.graph_unasked, asked.unasked);
}
