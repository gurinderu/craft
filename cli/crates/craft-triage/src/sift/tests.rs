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

// The Codex route (`codex-triage`) relies on today's repeat check: two review threads at one site fold into one
// finding, judged there and the other left a repeat row the session answers too, when their titles share at least 60%
// of their words — and the thread-id tail the skill appends to each title counts among those words, so whether two
// threads fold depends on their tails. These pin that behaviour as it stands; keeping two threads apart whatever their
// titles is deferred (realm @nick/craft, #887).

/// A review thread at `src/a.rs:4` as the Codex skill writes it: `title (thread …<tail>)`, its id ending in the tail.
fn thread(severity: &str, title: &str, tail: &str) -> Sifted {
    sifted(
        severity,
        &format!("{title} (thread …{tail})"),
        "src/a.rs:4",
        &format!("PRRT_kwDODKw3uc{tail}"),
    )
}

#[test]
fn two_threads_at_one_site_fold_when_their_titles_and_tails_share_most_words() {
    // `off by one 6 xgph` against `off by one 6 5gtl`: 5 of 6 words.
    let a = thread("Medium", "off by one", "6_xGph");
    let b = thread("Medium", "off by one", "6_5GTL");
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
}

#[test]
fn two_threads_with_one_title_stay_apart_when_their_tails_share_too_little() {
    // `off by one 6 xgph` against `off by one c7 a b`: 4 of 7 words, under 60%.
    let a = thread("Medium", "off by one", "6_xGph");
    let b = thread("Medium", "off by one", "c7-a_b");
    assert!(!repeats_finding(&a, &b));
    let c = collapse_repeats(vec![a.clone(), b.clone()]);
    assert_eq!((c.kept, c.repeated.len()), (vec![a, b], 0));
}

#[test]
fn two_threads_at_one_site_with_dissimilar_titles_stay_apart() {
    let a = thread("Medium", "off by one", "6_xGph");
    let b = thread("High", "unwrap on user input", "c7-a_b");
    assert!(!repeats_finding(&a, &b));
    let c = collapse_repeats(vec![a.clone(), b.clone()]);
    assert_eq!((c.kept, c.repeated.len()), (vec![a, b], 0));
}

#[test]
fn suggestion_only_threads_fold_or_not_by_their_tails() {
    // Both titled by the fallback `review thread`: 3 of 4 words with these tails, 2 of 5 with those.
    let x = thread("Low", "review thread", "6_xGph");
    assert!(repeats_finding(
        &x,
        &thread("Low", "review thread", "6_5GTL")
    ));
    assert!(!repeats_finding(
        &x,
        &thread("Low", "review thread", "c7-a_b")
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
