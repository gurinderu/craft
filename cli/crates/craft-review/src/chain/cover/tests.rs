use serde_json::json;

use super::{Covered, Depth, MIXED, composition, digest};
use crate::chain::{RoundRecord, file_record, record};
use crate::composition::State;
use crate::ledger::LedgerRow;
use crate::prompts::ReScope;
use crate::rereview::PriorRun;
use crate::state::{RunState, STATE_VERSION};

/// A round that read everything a run can ask.
fn deepest() -> Depth {
    Depth {
        light: false,
        strict: true,
        all_lenses: true,
        unit_scope: true,
        composition: "c".into(),
        extra: vec!["a".into(), "b".into()],
        optional: vec!["o".into(), "p".into()],
        gate: true,
        mutants: true,
    }
}

/// A finished run over `m..h` asked [`deepest`], whose gate ran and came out unknown.
fn run() -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "m", "head": "h", "dirty": false,
                 "files": ["a.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    s.chain.depth = Some(deepest());
    s
}

#[test]
fn each_ask_a_depth_did_not_reach_is_named_and_a_deeper_one_meets_them_all() {
    let deep = deepest();
    assert_eq!(deep.short_of(&deep), None);
    // Every lens ran: whatever choice of them is asked was met.
    let asked = Depth {
        composition: "other".into(),
        ..Depth::default()
    };
    assert_eq!(deep.short_of(&asked), None);
    let cases: [(Depth, &str); 9] = [
        (
            Depth {
                light: true,
                ..deepest()
            },
            "at light depth",
        ),
        (
            Depth {
                strict: false,
                ..deepest()
            },
            "without strict mode",
        ),
        (
            Depth {
                all_lenses: false,
                ..deepest()
            },
            "without every lens",
        ),
        (
            Depth {
                unit_scope: false,
                ..deepest()
            },
            "outside unit mode",
        ),
        (
            Depth {
                gate: false,
                ..deepest()
            },
            "without the mechanical gate",
        ),
        (
            Depth {
                mutants: false,
                ..deepest()
            },
            "without the mutants",
        ),
        (
            Depth {
                extra: vec!["a".into()],
                ..deepest()
            },
            "without the extra lens `b`",
        ),
        (
            Depth {
                optional: vec!["p".into()],
                ..deepest()
            },
            "without the optional lens `o`",
        ),
        (
            Depth {
                all_lenses: false,
                composition: "x".into(),
                ..deepest()
            },
            "with another choice of lenses",
        ),
    ];
    for (read, why) in cases {
        let asked = Depth {
            all_lenses: why == "without every lens",
            ..deepest()
        };
        assert_eq!(read.short_of(&asked).as_deref(), Some(why));
        assert_eq!(deepest().short_of(&read), None, "deeper than asked: {why}");
    }
}

#[test]
fn rounds_together_read_as_closely_as_the_shallowest() {
    let other = Depth {
        light: true,
        composition: "d".into(),
        extra: vec!["b".into()],
        optional: vec!["p".into()],
        ..Depth::default()
    };
    let want = Depth {
        light: true,
        composition: MIXED.into(),
        extra: vec!["b".into()],
        optional: vec!["p".into()],
        ..Depth::default()
    };
    assert_eq!(deepest().weakest(&other), want);
    assert_eq!(other.weakest(&deepest()), want);
    assert_eq!(deepest().weakest(&deepest()), deepest());
}

#[test]
fn a_round_reached_what_ran_of_what_it_was_asked() {
    let mut s = run();
    s.extra.ran = vec!["a".into(), "found".into()];
    s.extra.failed = vec![crate::extra::Failed {
        agent: "b".into(),
        why: "died".into(),
    }];
    let reached = Depth::reached(&s).unwrap();
    assert_eq!(reached.extra, ["a", "found"]);
    assert!(reached.gate && reached.mutants);
    s.gate = crate::gate::Gate::not_asked();
    assert!(!Depth::reached(&s).unwrap().gate);
    // Ended before its lenses: no named lens and no check of it ran.
    let mut s = run();
    s.exit = Some(crate::coverage::Exit {
        verdict: crate::coverage::NOTHING_TO_REVIEW.into(),
        line: String::new(),
        not_run: None,
        listed: None,
    });
    let reached = Depth::reached(&s).unwrap();
    assert!(reached.extra.is_empty() && reached.optional.is_empty());
    assert!(!reached.gate && !reached.mutants);
    // A run started before its ask was kept says nothing.
    s.chain.depth = None;
    assert_eq!(Covered::of(&s, "Approve"), None);
}

#[test]
fn a_round_over_fixes_covers_its_chain_and_a_whole_read_only_itself() {
    let before = Covered {
        merge_base: "earlier".into(),
        depth: Depth::default(),
        dirty: true,
        verdict: "Block".into(),
        ledger: "old".into(),
    };
    let mut s = run();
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
    assert_eq!(Covered::before(&s), Some(before));
    // The round before says nothing: only the fixes are known to be read.
    if let Some(p) = &mut s.chain.prior {
        p.covered = None;
    }
    let c = Covered::of(&s, "Approve").unwrap();
    assert_eq!((c.merge_base.as_str(), c.dirty), ("p", false));
    s.context.re_review = ReScope::Rescan;
    s.diff.dirty = true;
    let c = Covered::of(&s, "Approve").unwrap();
    assert_eq!((c.merge_base.as_str(), c.dirty), ("m", true));
    assert!(c.depth.strict);
    assert_eq!(Covered::before(&s), None);
}

#[test]
fn a_choice_of_lenses_is_the_same_whatever_its_order() {
    let lens = |n: &str, s| (n.to_owned(), s);
    let one = [lens("a", State::Off), lens("b", State::FirstRound)];
    let two = [lens("b", State::FirstRound), lens("a", State::Off)];
    let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let of = |l: &[(String, State)], a: Option<&[&str]>| composition(l, a.map(names).as_deref());
    assert_eq!(of(&one, Some(&["x", "y"])), of(&two, Some(&["y", "x"])));
    assert_ne!(of(&one, None), of(&one, Some(&[])));
    assert_ne!(of(&one, None), of(&[lens("a", State::Off)], None));
    assert_ne!(
        of(&one, None),
        of(&[lens("a", State::Off), lens("b", State::Off)], None)
    );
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
