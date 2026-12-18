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

/// A review files its run directory resolved, as the triage and the audit do: `<dir>/` and
/// `<dir>/./` name `<dir>` (realm @nick/craft, node #984); none stays none.
#[test]
fn a_record_names_its_run_directory_resolved_however_the_step_spells_it() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("1-1");
    std::fs::create_dir(&run).unwrap();
    let want = Js::str(run.canonicalize().unwrap().display().to_string());
    let base = d.path().display().to_string();
    for given in [
        format!("{base}/1-1"),
        format!("{base}/1-1/"),
        format!("{base}/./1-1"),
        format!("{base}/1-1/."),
    ] {
        let step = Obj::new()
            .with("verdict", Js::str("Approve"))
            .with("run", Js::str(given.as_str()));
        let r = cli_record(&step, Obj::new(), &At::default());
        assert_eq!(r.get("cliRun"), Some(&want), "{given}");
    }
    for step in [
        r#"{"verdict":"Approve"}"#,
        r#"{"verdict":"Approve","run":""}"#,
    ] {
        assert_eq!(record_of(step).get("cliRun"), Some(&Js::str("")), "{step}");
    }
}

/// A step's run reached through a link and `..` names the directory the system reaches, never the
/// one a lexical fold of `..` would (realm @nick/craft, node #984).
#[cfg(unix)]
#[test]
fn a_record_names_a_run_reached_through_a_link_and_dot_dot_by_where_it_leads() {
    let d = tempfile::tempdir().unwrap();
    let (via, real, _, _) = crate::linked_run::lay(d.path()).unwrap();
    let step = Obj::new()
        .with("verdict", Js::str("Approve"))
        .with("run", Js::str(via.display().to_string()));
    let r = cli_record(&step, Obj::new(), &At::default());
    assert_eq!(r.get("cliRun"), Some(&Js::str(real.display().to_string())));
}

/// A run directory whose name holds an unpaired surrogate, which no path can carry, is filed as the
/// step spelled it, never dropped; a run that is no string is filed as none.
#[test]
fn a_record_files_a_run_directory_no_path_can_carry_as_the_step_spelled_it() {
    let step = parse(r#"{"verdict":"Approve","run":"/r/\ud800/1-1/"}"#).unwrap();
    let step = step.as_obj().unwrap();
    let r = cli_record(step, Obj::new(), &At::default());
    assert_eq!(r.get("cliRun"), step.get("run"));
    assert!(
        r.get("cliRun").is_some_and(|v| v.as_str().is_none()),
        "{r:?}"
    );
    assert_eq!(
        record_of(r#"{"verdict":"Approve","run":7}"#).get("cliRun"),
        Some(&Js::str(""))
    );
}
