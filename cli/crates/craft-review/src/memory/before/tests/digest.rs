use serde_json::json;

use super::super::basis::basis;
use super::finding;
use crate::memory::{PriorDecision, RecordKind};

#[test]
fn the_digest_moves_with_the_finding_and_the_rule_but_not_the_line_or_rationale() {
    let r = PriorDecision {
        kind: RecordKind::Rule,
        title: "unwrap is fine".into(),
        ..PriorDecision::default()
    };
    let f = finding("Low");
    let mut moved = f.clone();
    moved["line"] = json!(40);
    moved["why"] = json!("rewritten · COVERED");
    assert_eq!(basis(&f, &r), basis(&moved, &r));
    for (k, v) in [
        ("title", "other"),
        ("file", "src/b.rs"),
        ("severity", "Medium"),
        ("ruleId", "R"),
        ("toolRule", "x"),
    ] {
        let mut g = f.clone();
        g[k] = json!(v);
        assert_ne!(basis(&f, &r), basis(&g, &r), "{k}");
    }
    for edit in [
        |r: &mut PriorDecision| r.title.push('!'),
        |r: &mut PriorDecision| r.reason.push('!'),
        |r: &mut PriorDecision| r.scope.push('!'),
        |r: &mut PriorDecision| r.lens.push('!'),
        |r: &mut PriorDecision| r.tool_rule.push('!'),
    ] {
        let mut s = r.clone();
        edit(&mut s);
        assert_ne!(basis(&f, &r), basis(&f, &s));
    }
}
