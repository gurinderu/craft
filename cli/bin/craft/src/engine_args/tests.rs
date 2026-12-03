//! Each command given its engine's arguments takes the options they stand for in place of its own
//! flags, refuses one asking for another command's work, and is refused beside the flags they
//! stand for.

use std::io::Write;
use std::path::PathBuf;

use clap::Parser;

use super::{
    Resumed, audit_resume, audit_start, review_comment, review_gate, review_resume, review_start,
    triage_resume, triage_start,
};
use crate::steps::Depth;

#[derive(Parser)]
struct Cli<T: clap::Args> {
    #[command(flatten)]
    c: T,
}

/// `T` parsed from `argv`.
fn parsed<T: clap::Args>(argv: &[&str]) -> T {
    Cli::<T>::try_parse_from(std::iter::once("craft").chain(argv.iter().copied()))
        .unwrap()
        .c
}

/// A file holding `json`, kept while the test runs.
fn args_file(json: &str) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(json.as_bytes()).unwrap();
    f
}

fn path_of(f: &tempfile::NamedTempFile) -> &str {
    f.path().to_str().unwrap()
}

#[test]
fn a_review_start_takes_every_option_from_the_engines_arguments() {
    let f = args_file(
        r#"{"repo":"/w","base":"main","depth":"light","fresh":true,"delta":true,"fullEvery":2,"strict":true,"allLenses":true,"gateFrom":"/g","priorDecisions":[{"id":"d"}],"extraLenses":["a","b"],"unitScope":true,"path":" crates/a ","comment":true,"optional":"all","_via":"audit","_recalled":true,"_recallDegraded":"cut","pr":7}"#,
    );
    let mut c: crate::steps::StartCommand = parsed(&[
        "--engine-args",
        path_of(&f),
        "--record",
        "1.0.0",
        "--craft-root",
        "/p",
    ]);
    review_start(&mut c).unwrap().unwrap();
    let s = &c.start;
    assert_eq!(s.cwd, PathBuf::from("/w"));
    assert_eq!(s.base.as_deref(), Some("main"));
    assert_eq!(s.depth, Depth::Light);
    assert!(
        s.fresh
            && s.delta
            && s.strict
            && s.all_lenses
            && s.unit_scope
            && s.comment
            && s.nested
            && s.no_recall
    );
    assert_eq!(s.full_every, 2);
    assert!(!s.no_gate);
    assert_eq!(s.gate_from, Some(PathBuf::from("/g")));
    assert_eq!(
        s.prior_decisions_read,
        Some(Ok(serde_json::json!([{ "id": "d" }])))
    );
    assert_eq!(s.extra_lenses.as_deref(), Some("a,b"));
    assert_eq!(s.path.as_deref(), Some("crates/a"));
    assert_eq!(s.optional.as_deref(), Some("all"));
    assert_eq!(s.via.as_deref(), Some("audit"));
    assert_eq!(s.recall_degraded.as_deref(), Some("cut"));
    assert_eq!(s.pr, Some(7));
    assert_eq!(
        (s.record.as_deref(), s.craft_root.clone()),
        (Some("1.0.0"), Some(PathBuf::from("/p"))),
        "the driver's own flags stand"
    );
}

#[test]
fn a_review_start_given_nothing_keeps_the_binarys_defaults() {
    let f = args_file(r#"{"gate":false}"#);
    let mut c: crate::steps::StartCommand = parsed(&["--engine-args", path_of(&f)]);
    review_start(&mut c).unwrap().unwrap();
    let s = &c.start;
    assert_eq!(
        (s.cwd.clone(), s.base.clone(), s.depth, s.full_every),
        (PathBuf::from("."), None, Depth::Full, 3)
    );
    assert!(s.no_gate && !s.nested && !s.no_recall);
    assert_eq!(
        (s.via.clone(), s.pr, s.prior_decisions_read.clone()),
        (None, None, None)
    );
}

#[test]
fn a_command_refuses_arguments_asking_for_another_ones_work() {
    let resume = args_file(r#"{"run":"/r"}"#);
    let mut start: crate::steps::StartCommand = parsed(&["--engine-args", path_of(&resume)]);
    let r = review_start(&mut start).unwrap().unwrap_err();
    assert_eq!(
        r[0].why,
        "review: its arguments ask for a resumed run (run=), which `craft review start` does not run. Nothing ran."
    );
    let mut gate: crate::steps::GateArgs = parsed(&["--engine-args", path_of(&resume)]);
    assert!(review_gate(&mut gate).unwrap().is_err());
    let other: Resumed<crate::steps::SubmitArgs> = parsed(&[
        "--run",
        "/other",
        "--resume",
        "--engine-args",
        path_of(&resume),
    ]);
    assert!(review_resume(&other).unwrap().is_err(), "another run");
    let same: Resumed<crate::steps::SubmitArgs> =
        parsed(&["--run", "/r", "--resume", "--engine-args", path_of(&resume)]);
    review_resume(&same).unwrap().unwrap();
}

#[test]
fn the_gate_and_a_publication_take_theirs() {
    let gate = args_file(r#"{"gateOnly":true,"repo":"/w","base":"v1"}"#);
    let mut g: crate::steps::GateArgs = parsed(&["--engine-args", path_of(&gate)]);
    review_gate(&mut g).unwrap().unwrap();
    assert_eq!(
        (g.cwd, g.base.as_deref()),
        (PathBuf::from("/w"), Some("v1"))
    );
    let publish = args_file(r#"{"run":"/r","comment":true,"pr":9}"#);
    let mut c: crate::comment::CommentCommand =
        parsed(&["--run", "/r", "--engine-args", path_of(&publish)]);
    review_comment(&mut c).unwrap().unwrap();
    assert_eq!(c.comment.pr, Some(9));
    let mut elsewhere: crate::comment::CommentCommand =
        parsed(&["--run", "/x", "--engine-args", path_of(&publish)]);
    assert!(review_comment(&mut elsewhere).unwrap().is_err());
}

#[test]
fn a_triage_start_takes_its_sources_and_lists_as_given() {
    let f = args_file(
        r#"{"repo":"/w","report":"/r.md","pr":7,"base":"HEAD","prBase":"main","priorLedger":[],"priorDecisions":"[{}]"}"#,
    );
    let mut c: crate::triage::StartCommand = parsed(&["--engine-args", path_of(&f)]);
    triage_start(&mut c).unwrap().unwrap();
    let s = &c.start;
    assert_eq!(
        [&s.repo, &s.report, &s.pr, &s.base, &s.pr_base],
        ["/w", "/r.md", "7", "HEAD", "main"]
    );
    assert_eq!(
        (
            s.prior_ledger_text.as_deref(),
            s.prior_decisions_text.as_deref()
        ),
        (Some("[]"), Some("[{}]"))
    );
    let bad = args_file(r#"{"depth":1,"repo":"rel"}"#);
    let mut c: crate::triage::StartCommand = parsed(&["--engine-args", path_of(&bad)]);
    assert_eq!(
        triage_start(&mut c).unwrap().unwrap_err().len(),
        2,
        "every refusal at once"
    );
    let resume = args_file(r#"{"run":"/r"}"#);
    let s: Resumed<crate::triage::SubmitArgs> =
        parsed(&["--run", "/r", "--resume", "--engine-args", path_of(&resume)]);
    triage_resume(&s).unwrap().unwrap();
}

#[test]
fn an_audit_start_takes_its_scope_budgets_switches_and_memory() {
    let f = args_file(
        r#"{"repo":"/w","path":["a","-b"],"batchBytes":"9","lensAgents":3,"gate":false,"dimensions":false,"priorDecisions":[],"_recalled":true,"_recallDegraded":"x"}"#,
    );
    let mut c: crate::audit::StartCommand =
        parsed(&["--engine-args", path_of(&f), "--gate-budget", "540"]);
    audit_start(&mut c).unwrap().unwrap();
    let s = &c.start;
    assert_eq!(
        (s.cwd.clone(), s.path.clone()),
        (PathBuf::from("/w"), vec!["a".to_owned(), "-b".to_owned()])
    );
    assert_eq!(
        (
            s.batch_bytes.get(),
            s.lens_agents.map(std::num::NonZeroUsize::get)
        ),
        (9, Some(3))
    );
    assert!(s.no_gate && s.no_dimensions && s.no_recall);
    assert_eq!(
        (
            s.prior_decisions_value.clone(),
            s.recall_degraded.as_deref()
        ),
        (Some(serde_json::json!([])), Some("x"))
    );
    let none = args_file("{}");
    let mut d: crate::audit::StartCommand = parsed(&["--engine-args", path_of(&none)]);
    audit_start(&mut d).unwrap().unwrap();
    assert_eq!(
        (
            d.start.batch_bytes.get(),
            d.start.lens_agents,
            d.start.no_gate
        ),
        (150_000, None, false)
    );
    let resume = args_file(r#"{"run":"/r","craftRoot":"/p"}"#);
    let s: Resumed<crate::audit::SubmitArgs> =
        parsed(&["--run", "/r", "--resume", "--engine-args", path_of(&resume)]);
    audit_resume(&s).unwrap().unwrap();
}

#[test]
fn the_engines_arguments_stand_in_for_the_flags_and_are_refused_beside_them() {
    for argv in [
        &["--engine-args", "-", "--base", "main"][..],
        &["--engine-args", "-", "--prior-decisions", "-"],
        &["--engine-args", "-", "--pr", "3"],
    ] {
        assert!(
            Cli::<crate::steps::StartCommand>::try_parse_from(
                std::iter::once("craft").chain(argv.iter().copied())
            )
            .is_err(),
            "{argv:?}"
        );
    }
    assert!(
        Cli::<crate::triage::StartCommand>::try_parse_from([
            "craft",
            "--engine-args",
            "-",
            "--report",
            "/r"
        ])
        .is_err()
    );
    assert!(
        Cli::<crate::audit::StartCommand>::try_parse_from([
            "craft",
            "--engine-args",
            "-",
            "--path",
            "a"
        ])
        .is_err()
    );
    assert!(
        Cli::<crate::audit::StartCommand>::try_parse_from([
            "craft",
            "--engine-args",
            "-",
            "--gate-budget",
            "540"
        ])
        .is_ok(),
        "the driver's own budget stands beside them"
    );
    assert!(
        Cli::<Resumed<crate::triage::SubmitArgs>>::try_parse_from([
            "craft",
            "--run",
            "/r",
            "--engine-args",
            "-"
        ])
        .is_err(),
        "only a resume takes them"
    );
    assert!(
        Cli::<crate::comment::CommentCommand>::try_parse_from([
            "craft",
            "--run",
            "/r",
            "--engine-args",
            "-",
            "--pr",
            "2"
        ])
        .is_err()
    );
    assert!(
        Cli::<crate::steps::GateArgs>::try_parse_from([
            "craft",
            "--engine-args",
            "-",
            "--base",
            "x"
        ])
        .is_err()
    );
}

#[test]
fn arguments_that_are_no_object_are_refused_and_a_file_that_cannot_be_read_is_an_error() {
    let f = args_file("[1]");
    let mut c: crate::triage::StartCommand = parsed(&["--engine-args", path_of(&f)]);
    let r = triage_start(&mut c).unwrap().unwrap_err();
    assert_eq!(
        r[0].why,
        "the engine's arguments cannot be read: they are [1], not an object. Nothing ran."
    );
    let mut missing: crate::triage::StartCommand =
        parsed(&["--engine-args", "/nonexistent/args.json"]);
    assert!(triage_start(&mut missing).is_err());
}
