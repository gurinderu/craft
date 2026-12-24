use serde_json::json;

use super::{Covered, Given, digest, given};
use crate::chain::depth::tests::run;
use crate::chain::{Depth, RoundRecord, file_record, record};
use crate::git::across::Across;
use crate::ledger::LedgerRow;
use crate::memory::Memory;
use crate::prompts::ReScope;
use crate::rereview::PriorRun;

/// A list of one record, `id`.
fn one(id: &str) -> Given {
    Given::from([(id.to_owned(), id.to_owned())])
}

/// Lenses not sent over what an incomplete round had read read it at that round's depth (realm
/// @nick/craft, node #1058).
#[test]
fn a_round_that_leaned_on_an_incomplete_one_covers_at_the_weaker_depth() {
    let mut s = run();
    let own = Covered::of(&s, "Warning").unwrap().depth;
    assert!(!own.light);
    let light = Depth { light: true, ..own };
    s.rounds.narrow = serde_json::from_value(json!({
        "prior": {"depth": light},
        "starts": {"rust:errors": {"commit": "c", "from": "b", "round": 1, "files": []}}
    }))
    .unwrap();
    assert!(Covered::of(&s, "Warning").unwrap().depth.light);
}

/// A round over fixes beside other files git says nothing of, or given other records, than the
/// round before it does not vouch for what that one read.
#[test]
fn a_round_over_fixes_keeps_only_the_files_and_records_the_chain_shares() {
    let mut s = run();
    let covered = |untracked: &str, given: Option<Given>| Covered {
        untracked: untracked.into(),
        given,
        ..Covered::default()
    };
    s.context.re_review = ReScope::Fixes;
    s.chain.untracked = "now".into();
    s.chain.given = Some(one("a"));
    for (before, untracked, given) in [
        (covered("now", Some(one("a"))), "now", Some(one("a"))),
        (covered("then", Some(one("a"))), "", Some(one("a"))),
        (covered("", Some(one("a"))), "", Some(one("a"))),
        (covered("now", Some(one("b"))), "now", None),
        (covered("now", None), "now", None),
    ] {
        s.chain.prior = Some(PriorRun {
            covered: Some(before),
            ..PriorRun::default()
        });
        let c = Covered::of(&s, "Approve").unwrap();
        assert_eq!((c.untracked.as_str(), c.given), (untracked, given));
    }
}

#[test]
fn a_round_over_fixes_covers_its_chain_and_a_whole_read_only_itself() {
    let before = Covered {
        merge_base: "earlier".into(),
        depth: Depth::default(),
        dirty: true,
        untracked: "then".into(),
        brought: vec!["t1".into()],
        given: Some(one("a")),
        verdict: "Block".into(),
        of_fixes: false,
        ledger: "old".into(),
    };
    let mut s = run();
    s.chain.untracked = "now".into();
    s.chain.given = Some(one("a"));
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
    assert_eq!((c.untracked.as_str(), c.brought.len()), ("", 2));
    assert_eq!(c.given, Some(one("a")));
    assert_eq!(Covered::before(&s), Some(before));
    // The round before says nothing: only the fixes are known to be read.
    if let Some(p) = &mut s.chain.prior {
        p.covered = None;
    }
    let c = Covered::of(&s, "Approve").unwrap();
    assert_eq!((c.merge_base.as_str(), c.dirty), ("p", false));
    assert_eq!(
        (c.brought, c.given),
        (vec!["t2".to_owned()], Some(one("a")))
    );
    assert_eq!(c.untracked, "now");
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
    let c = Covered::of(&s, "Warning").unwrap();
    assert_eq!(c.given, Some(Given::new()));
}

/// Every word of a record tells it from another, and it is named by the store's own id.
#[test]
fn a_given_record_is_known_by_all_it_says() {
    let read = |edit: &[(&str, &str)]| {
        let mut r = json!({
            "id": "d-1", "kind": "decision", "title": "t", "scope": "src", "reason": "r",
            "when": "2026-01-02", "decidedBy": "human"
        });
        for (k, v) in edit {
            r[*k] = json!(v);
        }
        given(&Memory::open(Some(Ok(json!([r]))))).unwrap()
    };
    let plain = read(&[]);
    assert_eq!(plain.values().collect::<Vec<_>>(), ["d-1"]);
    assert_eq!(read(&[]), plain);
    for edit in [
        ("kind", "question"),
        ("title", "u"),
        ("scope", "."),
        ("reason", "s"),
        ("when", "2026-01-03"),
        ("decidedBy", "agent"),
    ] {
        assert!(!read(&[edit]).keys().eq(plain.keys()), "{edit:?}");
    }
    assert_eq!(given(&Memory::open(None)), Some(Given::new()));
    assert_eq!(given(&Memory::open(Some(Err("not JSON".into())))), None);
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
