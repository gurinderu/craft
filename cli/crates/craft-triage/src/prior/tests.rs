use super::*;

fn ledger(text: &str) -> BTreeMap<JsString, Row> {
    let entries = craft_store::js::parse(text).unwrap();
    ledger_by_id(entries.as_arr().unwrap())
}

#[test]
fn the_prior_ledger_is_read_as_far_as_its_entries_are_objects() {
    let by = ledger(
        r#"[{"stable_id":"a","verdict":"reject","reason":"no"},"not an object",null,
            {"stable_id":7,"sifted":true},{"verdict":null},{"stable_id":1.0,"reason":[1,2]}]"#,
    );
    assert_eq!(by.len(), 4);
    assert_eq!(by[&JsString::from("a")].text("reason"), "no");
    assert_eq!(
        by[&JsString::from("a")].0.get("sifted"),
        Some(&Js::Bool(false))
    );
    assert_eq!(
        by[&JsString::from("7")].0.get("sifted"),
        Some(&Js::Bool(true))
    );
    assert_eq!(by[&JsString::from("7")].verdict(), "");
    assert_eq!(by[&JsString::from("undefined")].verdict(), "");
    assert_eq!(by[&JsString::from("1")].text("reason"), "1,2");
}

#[test]
fn a_later_entry_under_one_id_replaces_an_earlier_one() {
    let by = ledger(
        r#"[{"stable_id":"a","verdict":"accept","reason":"first"},{"stable_id":"a","verdict":"reject","reason":"last"}]"#,
    );
    assert_eq!(
        settled_prior(&by, &"a".into()).map(|e| e.text("reason").into_owned()),
        Some("last".into())
    );
}

#[test]
fn only_a_judged_reject_defer_or_needs_decision_is_settled() {
    let by = ledger(
        r#"[{"stable_id":"r","verdict":"reject","reason":"no"},
            {"stable_id":"a","verdict":"accept","reason":"ok"},
            {"stable_id":"c","verdict":"conflict","reason":"x"},
            {"stable_id":"u","verdict":"needs-decision","reason":"carried: NOT JUDGED — died"},
            {"stable_id":"s","verdict":"defer","reason":"later","sifted":true},
            {"stable_id":"m","verdict":"reject","reason":"SIFTED BEFORE VALIDATION — y"}]"#,
    );
    assert_eq!(
        settled_prior(&by, &"r".into()).map(|e| e.text("reason").into_owned()),
        Some("no".into())
    );
    for id in ["a", "c", "u", "s", "m", "missing"] {
        assert!(settled_prior(&by, &id.into()).is_none(), "{id}");
    }
}

#[test]
fn ids_apart_only_in_an_unpaired_surrogate_stay_apart() {
    let by = ledger(
        r#"[{"stable_id":"x\ud800","verdict":"reject","reason":"one"},{"stable_id":"x\ud801","verdict":"reject","reason":"two"}]"#,
    );
    assert_eq!(by.len(), 2);
    let id = JsString::from_utf16(vec![u16::from(b'x'), 0xd801]);
    assert_eq!(
        settled_prior(&by, &id).map(|e| e.text("reason").into_owned()),
        Some("two".into())
    );
}

#[test]
fn a_thread_finding_takes_its_plain_rows_verdict_only_when_it_alone_holds_that_plain_id() {
    let by = ledger(
        r#"[{"stable_id":"b","verdict":"reject","reason":"old"},
            {"stable_id":"b::T2","verdict":"defer","reason":"new"},
            {"stable_id":"s","verdict":"reject","reason":"x","sifted":true}]"#,
    );
    let reason = |id: &str, base: &str, sole| {
        carried_prior(&by, &id.into(), &base.into(), sole).map(|e| e.text("reason").into_owned())
    };
    assert_eq!(reason("b::T1", "b", true), Some("old".into()));
    assert_eq!(reason("b::T1", "b", false), None);
    assert_eq!(reason("b::T2", "b", false), Some("new".into()));
    assert_eq!(reason("b::T2", "b", true), Some("new".into()));
    assert_eq!(reason("b", "b", false), Some("old".into()));
    assert_eq!(reason("s::T1", "s", true), None);
    assert_eq!(reason("c::T1", "c", true), None);
}
