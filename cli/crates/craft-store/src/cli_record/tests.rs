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
