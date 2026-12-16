//! The memory rule by store identity: what keeps a read, and the recall's noise that does not.

use std::collections::BTreeSet;

use super::moved;
use crate::read::{Held, Read, ReadFile};

/// A decision recalled with the id `id`, the store's own ids `stores`, dated `when`, over `scope`.
fn rec(id: &str, stores: &[&str], when: &str, scope: &str) -> Held {
    Held {
        id: id.into(),
        stores: stores.iter().map(|s| (*s).to_owned()).collect(),
        when: when.into(),
        kind: "decision".into(),
        scope: scope.into(),
        text: "t".into(),
        ..Held::default()
    }
}

/// The decision `#1` (derived id `decision-1`), dated 2026-01-01, over `.`.
fn r1() -> Held {
    rec("decision-1", &["#1"], "2026-01-01", ".")
}

/// `h` alone, as a round's list.
fn one(h: &Held) -> Vec<Held> {
    vec![h.clone()]
}

fn passed(mut h: Held) -> Held {
    h.passed = true;
    h
}

/// A round started on 2026-12-10 whose memory held `all`.
fn round(all: &[Held]) -> Read {
    Read {
        at: "2026-12-10".into(),
        memory: Some(all.to_vec()),
        ..Read::default()
    }
}

/// `a.rs` read under `over`.
fn a(over: &[Held]) -> ReadFile {
    ReadFile {
        path: "a.rs".into(),
        records: over.to_vec(),
        ..ReadFile::default()
    }
}

/// Why the read of `a.rs` moved: the prior round held `before` (over `a.rs`, then all of it), this
/// one `now`, its recall naming `out` out of force.
fn why(before: (&[Held], &[Held]), now: (&[Held], &[Held]), out: &[&str]) -> Option<String> {
    let out: BTreeSet<&str> = out.iter().copied().collect();
    moved(
        (&a(now.0), &a(before.0)),
        (&round(before.1), &round(now.1)),
        &out,
    )
}

#[test]
fn a_record_recalled_in_one_round_and_simply_absent_from_the_other_is_noise() {
    let old = rec("decision-2", &["#2"], "2025-06-01", ".");
    let mut copied = r1();
    copied.when = "2025-01-01".into();
    for (what, got) in [
        (
            "held unchanged",
            why((&[r1()], &[r1()]), (&[r1()], &[r1()]), &[]),
        ),
        (
            "missing from this recall",
            why((&[r1()], &[r1()]), (&[], &[]), &[]),
        ),
        (
            "an old record recalled only now",
            why((&[], &[]), (&one(&old), &[old]), &[]),
        ),
        (
            "dated before the prior round in its copy",
            why((&[r1()], &[r1()]), (&one(&copied), &[copied]), &[]),
        ),
        (
            "known by its store id though its label moved",
            why(
                (&[r1()], &[r1()]),
                (
                    &[rec("decision-x", &["#1"], "2026-01-01", ".")],
                    &[rec("decision-x", &["#1"], "2026-01-01", ".")],
                ),
                &[],
            ),
        ),
    ] {
        assert_eq!(got, None, "{what}");
    }
}

#[test]
fn a_record_is_known_by_its_store_id_though_its_label_moved() {
    let mut moved = rec("decision-x", &["#1"], "2026-01-01", "src");
    assert_eq!(
        why((&[r1()], &[r1()]), (&one(&moved), &one(&moved)), &[]),
        Some("memory record #1 changed its kind, scope, lenses or deferral".into()),
        "an edit is seen across a label that moved"
    );
    moved.scope = ".".into();
    assert_eq!(
        why((&[r1()], &[r1()]), (&one(&moved), &one(&moved)), &[]),
        None
    );
}

#[test]
fn a_record_out_of_force_now_is_matched_by_its_store_id_not_its_derived_label() {
    let want = Some("memory record #1 is out of force now".to_owned());
    // The cold read's probe: the recall names `#7`-like store ids stale, the read holds the
    // derived label.
    assert_eq!(why((&[r1()], &[r1()]), (&[], &[]), &["#1"]), want, "stale");
    assert_eq!(
        why((&[], &[r1()]), (&[], &[]), &["#1"]),
        want,
        "over another file only"
    );
    assert_eq!(
        why((&[r1()], &[r1()]), (&[], &[]), &["decision-9"]),
        None,
        "another record's id"
    );
}

#[test]
fn a_scope_that_widened_onto_the_file_or_narrowed_off_it_keeps_the_read() {
    let on_b = rec("decision-1", &["#1"], "2026-01-01", "b.rs");
    assert_eq!(
        why((&[], &one(&on_b)), (&[r1()], &[r1()]), &[]),
        Some("memory record #1 changed its kind, scope, lenses or deferral".into()),
        "the cold read's probe: b.rs widened to ."
    );
    assert_eq!(
        why((&[], &[r1()]), (&[r1()], &[r1()]), &[]),
        Some("memory record #1 now reaches it".into()),
        "held over another file before"
    );
    assert_eq!(
        why((&[r1()], &[r1()]), (&[], &[r1()]), &[]),
        Some("memory record #1 no longer reaches it".into()),
        "held over another file now"
    );
}

#[test]
fn a_record_the_launcher_passed_in_one_round_and_not_the_other_keeps_the_read() {
    let p = passed(r1());
    for (what, got, said) in [
        (
            "the cold read's probe: passed, then not held",
            why((&one(&p), &one(&p)), (&[], &[]), &[]),
            "was passed to the prior round and is not held now",
        ),
        (
            "passed, then recalled",
            why((&one(&p), &one(&p)), (&[r1()], &[r1()]), &[]),
            "was passed in one round and recalled in the other",
        ),
        (
            "passed only now",
            why((&[], &[]), (&one(&p), &[p]), &[]),
            "is passed now and was not held before",
        ),
    ] {
        let got = got.unwrap_or_default();
        assert!(
            got.starts_with("memory record #1 ") && got.ends_with(said),
            "{what}: {got}"
        );
    }
}

/// An edit of a held record.
type Edit = fn(&mut Held);

#[test]
fn a_record_both_rounds_held_edited_keeps_the_read() {
    let edits: [(&str, Edit, &str); 8] = [
        (
            "kind",
            |h| h.kind = "rule".into(),
            "changed its kind, scope, lenses or deferral",
        ),
        (
            "scope",
            |h| h.scope = "src".into(),
            "changed its kind, scope, lenses or deferral",
        ),
        (
            "lenses",
            |h| h.lens = "errors".into(),
            "changed its kind, scope, lenses or deferral",
        ),
        (
            "deferral",
            |h| h.deferred = true,
            "changed its kind, scope, lenses or deferral",
        ),
        ("text", |h| h.text = "u".into(), "changed its text"),
        (
            "re-dated after",
            |h| h.when = "2026-12-12".into(),
            "is re-dated 2026-12-12, not before the prior round",
        ),
        (
            "re-dated its day",
            |h| h.when = "2026-12-10".into(),
            "is re-dated 2026-12-10, not before the prior round",
        ),
        (
            "no date now",
            |h| h.when = String::new(),
            "no longer names a date",
        ),
    ];
    for (what, edit, said) in edits {
        let mut now = r1();
        edit(&mut now);
        let got = why((&[r1()], &[r1()]), (&one(&now), &[now]), &[]);
        assert_eq!(got, Some(format!("memory record #1 {said}")), "{what}");
    }
}

#[test]
fn a_record_only_this_round_holds_dated_since_the_prior_round_or_undated_keeps_the_read() {
    for (when, said) in [
        (
            "2026-12-11",
            "is dated 2026-12-11, not before the prior round",
        ),
        (
            "2026-12-10",
            "is dated 2026-12-10, not before the prior round",
        ),
        ("", "names no date"),
    ] {
        let new = rec("decision-3", &["#3"], when, ".");
        let got = why((&[], &[]), (&one(&new), &[new]), &[]);
        assert_eq!(got, Some(format!("memory record #3 {said}")), "{when:?}");
    }
}

#[test]
fn a_prior_round_that_kept_no_memory_is_judged_by_the_records_digest() {
    let (mut f, mut pf) = (a(&[]), a(&[]));
    let before = Read::default();
    let now = round(&[]);
    assert_eq!(moved((&f, &pf), (&before, &now), &BTreeSet::new()), None);
    f.memory = "d1".into();
    pf.memory = "d0".into();
    assert_eq!(
        moved((&f, &pf), (&before, &now), &BTreeSet::new()).as_deref(),
        Some("the memory records over it changed")
    );
}

#[test]
fn a_round_whose_recall_did_not_read_the_store_keeps_every_read() {
    let out = BTreeSet::new();
    for (prior_unread, now_unread) in [("the recall agent died", ""), ("", "queryError: x")] {
        let (mut before, mut now) = (round(&[]), round(&[r1()]));
        before.memory_unread = prior_unread.into();
        now.memory_unread = now_unread.into();
        assert_eq!(
            moved((&a(&[]), &a(&[])), (&before, &now), &out).as_deref(),
            Some("a round's memory recall did not read the store"),
            "{prior_unread:?} {now_unread:?}"
        );
    }
}
