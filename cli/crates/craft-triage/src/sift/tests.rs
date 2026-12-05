use super::*;
use crate::finding::id_of;

fn sifted(severity: &str, title: &str, location: &str, thread: &str) -> Sifted {
    let f = Finding(
        Obj::new()
            .with("severity", Js::str(severity))
            .with("title", Js::str(title))
            .with("location", Js::str(location))
            .with("thread_id", Js::str(thread))
            .with("source", Js::str("review")),
    );
    let id = id_of(&f);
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
        let id = id_of(&f);
        Sifted::new(f, id)
    };
    let (a, b) = (at("\\ud800.rs:10"), at("\\ud801.rs:10"));
    assert_eq!(a.file, JsString::from_utf16(vec![0xd800, 0x2e, 0x72, 0x73]));
    assert_eq!(a.line, 10);
    assert!(!repeats_finding(&a, &b));
    assert!(repeats_finding(&a, &at(" \\ud800.rs:12")));
}

// The Codex route (`codex-triage`) relies on today's repeat check: two review threads at one site whose titles share
// most words fold into one finding, judged there, the other left a repeat row the session answers too. This pins that
// behaviour as it stands; keeping two threads apart is deferred (realm @nick/craft, #887).

#[test]
fn two_threads_at_one_site_with_near_titles_fold_into_one_and_leave_a_repeat_row() {
    let a = sifted(
        "Medium",
        "off by one (thread …aaa111)",
        "src/a.rs:4",
        "PRRT_aaa111",
    );
    let b = sifted(
        "Medium",
        "off by one (thread …bbb222)",
        "src/a.rs:4",
        "PRRT_bbb222",
    );
    assert_ne!(a.stable_id, b.stable_id);
    let c = collapse_repeats(vec![a.clone(), b.clone()]);
    assert_eq!(c.kept, std::slice::from_ref(&a));
    let rows: Vec<Js> = c
        .repeated
        .iter()
        .map(|r| Js::from(repeat_entry(r)))
        .collect();
    assert_eq!(rows.len(), 1);
    let row = rows[0].as_obj().unwrap();
    assert_eq!(row.text_units("stable_id"), b.stable_id);
    assert_eq!(row.get("sifted"), Some(&Js::Bool(true)));
    assert_eq!(row.text_units("repeat_of"), a.stable_id);
    // Two suggestion-only threads, both titled by the fallback, fold too with real thread-id tails.
    let s = |tail: &str, id: &str| {
        sifted(
            "Low",
            &format!("review thread (thread …{tail})"),
            "src/a.rs:4",
            id,
        )
    };
    assert!(repeats_finding(
        &s("6_xGph", "PRRT_kwDODKw3uc6_xGph"),
        &s("6_5GTL", "PRRT_kwDODKw3uc6_5GTL")
    ));
}

#[test]
fn a_thread_and_a_finding_without_one_at_one_site_fold_by_their_words() {
    let thread = sifted(
        "Low",
        "off by one (thread …aaa111)",
        "src/a.rs:4",
        "PRRT_aaa111",
    );
    let bare = sifted("High", "off by one", "src/a.rs:5", "");
    assert!(repeats_finding(&thread, &bare));
    let c = collapse_repeats(vec![thread.clone(), bare.clone()]);
    assert_eq!(c.kept, std::slice::from_ref(&bare));
    assert_eq!(
        (&c.repeated[0].finding, &c.repeated[0].of),
        (&thread, &bare.stable_id)
    );
}
