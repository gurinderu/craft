use super::*;
use crate::finding::stable_id;

fn sifted(severity: &str, title: &str, location: &str, thread: &str) -> Sifted {
    let f = Finding(
        Obj::new()
            .with("severity", Js::str(severity))
            .with("title", Js::str(title))
            .with("location", Js::str(location))
            .with("thread_id", Js::str(thread))
            .with("source", Js::str("review")),
    );
    let id = stable_id(&f);
    Sifted::new(f, id)
}

#[test]
fn a_repeat_is_the_same_thread_or_the_same_site_and_words() {
    let a = sifted("Low", "memory leak", "src/a.rs:10", "");
    assert!(repeats_finding(
        &a,
        &sifted("Low", "leak of memory", "src/a.rs:13", "")
    ));
    assert!(!repeats_finding(
        &a,
        &sifted("Low", "leak of memory", "src/a.rs:14", "")
    ));
    assert!(!repeats_finding(
        &a,
        &sifted("Low", "leak here", "src/a.rs:10", "")
    ));
    assert!(!repeats_finding(
        &a,
        &sifted("Low", "memory leak", "src/b.rs:10", "")
    ));
    assert!(repeats_finding(
        &a,
        &sifted("Low", "memory leak", "src/a.rs", "")
    ));
    let t = sifted("Low", "x", "", "T1");
    assert!(repeats_finding(&t, &sifted("Low", "y", "z.rs:1", "T1")));
    let none = sifted("Low", "memory leak", "", "");
    assert!(!repeats_finding(&none, &none.clone()));
}

#[test]
fn the_most_severe_repeat_is_kept_and_earlier_repeats_follow_it() {
    let low = sifted("Low", "memory leak", "src/a.rs:10", "");
    let mid = sifted("Medium", "leak of memory", "src/a.rs:11", "");
    let high = sifted("High", "the memory leak", "src/a.rs:12", "");
    let c = collapse_repeats(vec![mid.clone(), low.clone(), high.clone(), low.clone()]);
    assert_eq!(c.kept, std::slice::from_ref(&high));
    let of: Vec<(&JsString, &JsString)> = c
        .repeated
        .iter()
        .map(|r| (&r.finding.stable_id, &r.of))
        .collect();
    assert_eq!(
        of,
        [
            (&low.stable_id, &high.stable_id),
            (&mid.stable_id, &high.stable_id),
        ]
    );
}

#[test]
fn a_tie_in_severity_keeps_the_finding_already_kept() {
    let first = sifted("High", "memory leak", "src/a.rs:10", "");
    let second = sifted("High", "leak of memory", "src/a.rs:11", "");
    let c = collapse_repeats(vec![first.clone(), second.clone()]);
    assert_eq!(c.kept, std::slice::from_ref(&first));
    assert_eq!(c.repeated[0].finding, second);
}

#[test]
fn a_repeat_row_is_a_sifted_reject_naming_its_twin_in_the_engines_order() {
    let r = Repeat {
        finding: sifted("Low", "t", "a.rs:1", ""),
        of: "x".into(),
    };
    let row = Js::from(repeat_entry(&r)).compact();
    assert_eq!(
        row,
        r#"{"stable_id":"review::a.rs:1::t","verdict":"reject","sifted":true,"repeat_of":"x","reason":"SIFTED BEFORE VALIDATION — repeats x in this batch (same site, same title words); judged there"}"#
    );
}

#[test]
fn files_apart_only_in_an_unpaired_surrogate_are_two_sites() {
    let at = |location: &str| {
        let answer = format!(
            r#"{{"severity":"Low","title":"memory leak","location":"{location}","detail":"d","proposed_fix":"","thread_id":"","source":"r"}}"#
        );
        let f = Finding(
            craft_store::js::parse(&answer)
                .unwrap()
                .as_obj()
                .unwrap()
                .clone(),
        );
        let id = stable_id(&f);
        Sifted::new(f, id)
    };
    let (a, b) = (at("\\ud800.rs:10"), at("\\ud801.rs:10"));
    assert_eq!(a.file, JsString::from_utf16(vec![0xd800, 0x2e, 0x72, 0x73]));
    assert_eq!(a.line, 10);
    assert!(!repeats_finding(&a, &b));
    assert!(repeats_finding(&a, &at(" \\ud800.rs:12")));
}

/// Every order of `items`.
fn orders(items: &[Sifted]) -> Vec<Vec<Sifted>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for (i, first) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(i);
        for mut tail in orders(&rest) {
            tail.insert(0, first.clone());
            out.push(tail);
        }
    }
    out
}

fn thread_of(s: &Sifted) -> JsString {
    s.finding.0.text_units("thread_id")
}

/// The threads each kept finding was judged for: its own and its repeats'.
fn threads(c: &Collapsed) -> Vec<std::collections::BTreeSet<JsString>> {
    c.kept
        .iter()
        .map(|k| {
            let repeats = c.repeated.iter().filter(|r| r.of == k.stable_id);
            std::iter::once(thread_of(k))
                .chain(repeats.map(|r| thread_of(&r.finding)))
                .filter(|t| !t.is_empty())
                .collect()
        })
        .collect()
}

#[test]
fn findings_of_two_threads_never_repeat() {
    let a = sifted("Low", "memory leak", "src/a.rs:10", "T1");
    assert!(!repeats_finding(
        &a,
        &sifted("Low", "memory leak", "src/a.rs:10", "T2")
    ));
    assert!(!repeats_finding(
        &sifted("Low", "memory leak", "src/a.rs", "T1"),
        &sifted("Low", "memory leak", "src/a.rs", "T2")
    ));
    assert!(repeats_finding(
        &a,
        &sifted("Low", "leak of memory", "src/a.rs:12", "")
    ));
}

#[test]
fn two_threads_at_one_site_with_one_title_are_two_findings() {
    let c = collapse_repeats(Vec::from([
        sifted("Low", "memory leak", "src/a.rs:10", "T1"),
        sifted("Low", "memory leak", "src/a.rs:10", "T2"),
    ]));
    assert_eq!(c.kept.len(), 2, "{c:?}");
    assert!(c.repeated.is_empty(), "{c:?}");
    assert_ne!(c.kept[0].stable_id, c.kept[1].stable_id);
}

#[test]
fn the_same_thread_twice_is_one_finding_even_under_a_twin_without_one() {
    let first = sifted("Low", "x", "src/a.rs:1", "T1");
    let c = collapse_repeats(Vec::from([first.clone(), first]));
    assert_eq!((c.kept.len(), c.repeated.len()), (1, 0), "{c:?}");
    let c = collapse_repeats(Vec::from([
        sifted("Low", "memory leak", "src/a.rs:10", "T1"),
        sifted("High", "leak of memory", "src/a.rs:11", ""),
        sifted("Low", "other words", "src/z.rs:90", "T1"),
    ]));
    assert_eq!(c.kept.len(), 1, "{c:?}");
    assert_eq!(thread_of(&c.kept[0]), "");
    assert_eq!(threads(&c), [std::iter::once("T1".into()).collect()]);
}

#[test]
fn a_finding_without_a_thread_near_two_threads_folds_onto_one_at_most() {
    let x = |sev| sifted(sev, "memory leak", "src/a.rs:11", "");
    let t1 = |sev| sifted(sev, "leak of memory", "src/a.rs:10", "T1");
    let t2 = |sev| sifted(sev, "the memory leak", "src/a.rs:12", "T2");
    let orders = [
        vec![x("Low"), t1("Low"), t2("Low")],
        vec![t1("Low"), t2("Low"), x("Low")],
        vec![t1("Low"), x("High"), t2("Low")],
        vec![x("Low"), t1("High"), t2("High")],
    ];
    for order in orders {
        let c = collapse_repeats(order);
        assert_eq!(c.kept.len(), 2, "{c:?}");
        let held = threads(&c);
        assert!(held.iter().all(|t| t.len() == 1), "{held:?}");
        assert_ne!(held[0], held[1]);
    }
}

#[test]
fn a_thread_already_kept_takes_its_own_copy_never_a_twin_without_one() {
    let x = sifted("Low", "memory leak", "src/a.rs:11", "");
    let near = sifted("Low", "leak of memory", "src/a.rs:10", "T1");
    let far = sifted("Low", "other words", "src/z.rs:90", "T1");
    let t2 = sifted("Low", "the memory leak", "src/a.rs:12", "T2");
    for order in orders(&[x, near, far, t2]) {
        let c = collapse_repeats(order);
        let held = threads(&c);
        assert!(held.iter().all(|t| t.len() <= 1), "{held:?}");
        let all: Vec<&JsString> = held.iter().flatten().collect();
        let distinct: std::collections::BTreeSet<&JsString> = all.iter().copied().collect();
        assert_eq!(all.len(), distinct.len(), "{held:?}");
        assert_eq!(distinct.len(), 2, "{held:?}");
    }
}
