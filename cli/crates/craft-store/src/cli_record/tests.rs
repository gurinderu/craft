use super::*;
use crate::js::parse;

fn record_of(step: &str) -> Obj {
    let step = parse(step).unwrap().as_obj().unwrap().clone();
    cli_record(&step, Obj::new(), &At::default())
}

#[test]
fn a_release_reviews_record_names_its_pr_and_the_mark() {
    let r = record_of(r#"{"verdict":"Warning","pr":41,"release":true}"#);
    assert_eq!(
        (r.get("pr"), r.get("release")),
        (Some(&Js::Num(41.0)), Some(&Js::Bool(true)))
    );
}

#[test]
fn a_record_names_a_pr_alone_and_neither_where_the_step_has_none_or_odd_ones() {
    let r = record_of(r#"{"verdict":"Warning","pr":7}"#);
    assert_eq!((r.get("pr"), r.get("release")), (Some(&Js::Num(7.0)), None));
    for step in [
        r#"{"verdict":"Warning"}"#,
        r#"{"verdict":"Warning","pr":"7","release":"true"}"#,
        r#"{"verdict":"Warning","pr":0,"release":false}"#,
        r#"{"verdict":"Warning","pr":1.5,"release":null}"#,
        r#"{"verdict":"Warning","pr":-3}"#,
        r#"{"verdict":"Warning","pr":1152921504606846976}"#,
    ] {
        let r = record_of(step);
        assert_eq!((r.get("pr"), r.get("release")), (None, None), "{step}");
    }
}

#[test]
fn a_delta_read_across_a_merge_keeps_its_base_and_any_other_record_none() {
    let r = record_of(
        r#"{"verdict":"Warning","deltaBase":{"merge":"m","parent":"p","synthetic":"s"}}"#,
    );
    let kept = r.get("deltaBase").and_then(Js::as_obj).unwrap();
    assert_eq!(kept.get("synthetic"), Some(&Js::str("s")));
    for step in [
        r#"{"verdict":"Warning"}"#,
        r#"{"verdict":"Warning","deltaBase":"s"}"#,
        r#"{"verdict":"Warning","deltaBase":null}"#,
    ] {
        assert_eq!(record_of(step).get("deltaBase"), None, "{step}");
    }
}

#[test]
fn a_record_keeps_the_shadow_of_narrowing_and_any_other_record_none() {
    let r = record_of(r#"{"verdict":"Warning","narrowedShadow":{"pairs":2,"savingUsd":null}}"#);
    let kept = r.get("narrowedShadow").and_then(Js::as_obj).unwrap();
    assert_eq!(kept.get("pairs"), Some(&Js::Num(2.0)));
    assert_eq!(
        kept.get("savingUsd"),
        Some(&Js::Null),
        "unknown stays unknown"
    );
    for step in [
        r#"{"verdict":"Warning"}"#,
        r#"{"verdict":"Warning","narrowedShadow":3}"#,
    ] {
        assert_eq!(record_of(step).get("narrowedShadow"), None, "{step}");
    }
}
