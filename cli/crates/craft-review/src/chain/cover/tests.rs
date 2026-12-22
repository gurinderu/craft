use serde_json::json;

use super::{Covered, digest};
use crate::chain::depth::tests::run;
use crate::chain::{Depth, RoundRecord, file_record, record};
use crate::git::across::Across;
use crate::ledger::LedgerRow;
use crate::memory::Memory;
use crate::prompts::ReScope;
use crate::rereview::PriorRun;

#[test]
fn a_round_over_fixes_covers_its_chain_and_a_whole_read_only_itself() {
    let given = |id: &str, title: &str| json!({"id": id, "kind": "decision", "title": title, "reason": "r"});
    let had = |records: serde_json::Value| Memory::open(Some(Ok(records)));
    let digests = |m: &Memory| -> Vec<String> {
        let held = crate::read::records(m);
        held.iter().map(crate::read::Held::digest).collect()
    };
    let before = Covered {
        merge_base: "earlier".into(),
        depth: Depth::default(),
        dirty: true,
        untracked: "then".into(),
        brought: vec!["t1".into()],
        records: digests(&had(json!([given("a", "both"), given("b", "first only")]))),
        verdict: "Block".into(),
        ledger: "old".into(),
    };
    let mut s = run();
    s.chain.untracked = "now".into();
    s.memory = had(json!([given("a", "both"), given("c", "last only")]));
    let across = |synthetic: &str| Across {
        parent: "t2".into(),
        synthetic: synthetic.into(),
        ..Across::default()
    };
    s.diff.across = Some(across("s"));
    s.chain.prior = Some(PriorRun {
        head: "p".into(),
        covered: Some(before.clone()),
        ..PriorRun::default()
    });
    s.context.re_review = ReScope::Fixes;
    let c = Covered::of(&s, "Approve").unwrap();
    assert_eq!((c.merge_base.as_str(), c.dirty), ("earlier", true));
    assert_eq!((c.verdict.as_str(), &c.ledger), ("Approve", &digest(&[])));
    assert!(!c.depth.strict && !c.depth.gate);
    assert_eq!((c.untracked.as_str(), c.brought.len()), ("now", 2));
    assert_eq!(c.records, digests(&had(json!([given("a", "both")]))));
    assert_eq!(Covered::before(&s), Some(before));
    // The round before says nothing: only the fixes are known to be read.
    if let Some(p) = &mut s.chain.prior {
        p.covered = None;
    }
    let c = Covered::of(&s, "Approve").unwrap();
    assert_eq!((c.merge_base.as_str(), c.dirty), ("p", false));
    assert_eq!((c.brought, c.records.len()), (vec!["t2".to_owned()], 2));
    // A delta that fell back read what the merge brought.
    s.diff.across = Some(across(""));
    s.context.re_review = ReScope::Rescan;
    s.diff.dirty = true;
    let c = Covered::of(&s, "Approve").unwrap();
    assert_eq!((c.merge_base.as_str(), c.dirty), ("m", true));
    assert!(c.depth.strict && c.brought.is_empty());
    assert_eq!(Covered::before(&s), None);
    // A run that ended before its lenses applied no record.
    s.exit = Some(crate::coverage::Exit {
        verdict: crate::coverage::NOTHING_TO_REVIEW.into(),
        line: String::new(),
        not_run: None,
        listed: None,
    });
    assert!(Covered::of(&s, "Warning").unwrap().records.is_empty());
}

/// The link stays the finished format every binary reads; one written before the field reads as
/// one that says nothing.
#[test]
fn a_link_with_its_cover_is_one_older_binaries_read() {
    let dir = tempfile::tempdir().unwrap();
    let row = LedgerRow {
        title: "t".into(),
        ..LedgerRow::default()
    };
    let link = RoundRecord {
        covered: Covered::of(&run(), "Approve"),
        ..record("/r", "b", "h", 1, vec![row])
    };
    file_record(dir.path(), &link).unwrap();
    let text = std::fs::read_to_string(crate::chain::record_path(dir.path())).unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(raw["version"], 1);
    let back: RoundRecord = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(back.covered, link.covered);
    assert_eq!(digest(&back.ledger), digest(&link.ledger));
    raw.as_object_mut().unwrap().remove("covered");
    let old: RoundRecord = serde_json::from_value(raw).unwrap();
    assert_eq!(old.covered, None);
}
