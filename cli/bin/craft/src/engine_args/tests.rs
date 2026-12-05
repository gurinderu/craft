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

#[derive(Parser, Debug)]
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

/// `craft review start` given every review option in the engine's arguments, beside the driver's
/// own flags.
fn started_with_every_option() -> crate::steps::StartCommand {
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
    c
}

#[test]
fn a_review_start_takes_every_switch_from_the_engines_arguments() {
    let c = started_with_every_option();
    let s = &c.start;
    let switches = [
        s.fresh,
        s.delta,
        s.strict,
        s.all_lenses,
        s.unit_scope,
        s.comment,
        s.nested,
        s.no_recall,
    ];
    assert_eq!(switches, [true; 8]);
    assert!(!s.no_gate);
    assert_eq!(s.depth, Some(Depth::Light));
    assert_eq!(s.full_every, 2);
    assert_eq!(s.pr, Some(7));
    assert_eq!(
        (s.record.as_deref(), s.craft_root.clone()),
        (Some("1.0.0"), Some(PathBuf::from("/p"))),
        "the driver's own flags stand"
    );
}

#[test]
fn a_review_start_takes_every_value_from_the_engines_arguments() {
    let c = started_with_every_option();
    let s = &c.start;
    assert_eq!(s.cwd, PathBuf::from("/w"));
    assert_eq!(s.base.as_deref(), Some("main"));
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
}

#[test]
fn a_review_start_given_nothing_keeps_the_binarys_defaults() {
    let f = args_file(r#"{"gate":false}"#);
    let mut c: crate::steps::StartCommand = parsed(&["--engine-args", path_of(&f)]);
    review_start(&mut c).unwrap().unwrap();
    let s = &c.start;
    assert_eq!(
        (s.cwd.clone(), s.base.clone(), s.depth, s.full_every),
        (PathBuf::from("."), None, None, 3)
    );
    assert!(s.no_gate && !s.nested && !s.no_recall);
    assert_eq!(
        (s.via.clone(), s.pr, s.prior_decisions_read.clone()),
        (None, None, None)
    );
}

#[test]
fn a_review_start_keeps_a_named_full_depth_apart_from_none() {
    let f = args_file(r#"{"depth":"full","delta":true}"#);
    let mut c: crate::steps::StartCommand = parsed(&["--engine-args", path_of(&f)]);
    review_start(&mut c).unwrap().unwrap();
    assert_eq!(c.start.depth, Some(Depth::Full));
}

#[test]
fn a_command_refuses_arguments_asking_for_another_ones_work() {
    let resume = args_file(r#"{"run":"/r"}"#);
    let mut start: crate::steps::StartCommand = parsed(&["--engine-args", path_of(&resume)]);
    let r = review_start(&mut start).unwrap().unwrap_err();
    assert_eq!(
        r[0].why,
        "review: its arguments ask for a resumed run (run=), which `craft review start` does not run. Nothing ran — the hand-off garbled the command or its arguments, not the caller."
    );
    assert_eq!(r[0].class, craft_step::claude::args::UNREAD_CLASS);
    let mut gate: crate::steps::GateArgs = parsed(&["--engine-args", path_of(&resume)]);
    review_gate(&mut gate).unwrap().unwrap_err();
    let other: Resumed<crate::steps::SubmitArgs> = parsed(&[
        "--run",
        "/other",
        "--resume",
        "--engine-args",
        path_of(&resume),
    ]);
    let r = review_resume(&other).unwrap().expect_err("another run");
    assert_eq!(
        (r[0].why.as_str(), r[0].class.as_str()),
        (
            r#"review: its arguments name run="/r", not the run `craft review submit` was given ("/other"). Nothing ran — the hand-off garbled the command or its arguments, not the caller."#,
            craft_step::claude::args::UNREAD_CLASS
        )
    );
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
    review_comment(&mut elsewhere).unwrap().unwrap_err();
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
        Cli::<crate::steps::StartCommand>::try_parse_from(
            std::iter::once("craft").chain(argv.iter().copied()),
        )
        .unwrap_err();
    }
    Cli::<crate::triage::StartCommand>::try_parse_from([
        "craft",
        "--engine-args",
        "-",
        "--report",
        "/r",
    ])
    .unwrap_err();
    Cli::<crate::audit::StartCommand>::try_parse_from([
        "craft",
        "--engine-args",
        "-",
        "--path",
        "a",
    ])
    .unwrap_err();
    Cli::<crate::audit::StartCommand>::try_parse_from([
        "craft",
        "--engine-args",
        "-",
        "--gate-budget",
        "540",
    ])
    .expect("the driver's own budget stands beside them");
    Cli::<Resumed<crate::triage::SubmitArgs>>::try_parse_from([
        "craft",
        "--run",
        "/r",
        "--engine-args",
        "-",
    ])
    .expect_err("only a resume takes them");
    Cli::<crate::comment::CommentCommand>::try_parse_from([
        "craft",
        "--run",
        "/r",
        "--engine-args",
        "-",
        "--pr",
        "2",
    ])
    .unwrap_err();
    Cli::<crate::steps::GateArgs>::try_parse_from(["craft", "--engine-args", "-", "--base", "x"])
        .unwrap_err();
}

#[test]
fn arguments_that_are_no_object_are_refused_and_a_file_that_cannot_be_read_is_an_error() {
    let f = args_file("[1]");
    let mut c: crate::triage::StartCommand = parsed(&["--engine-args", path_of(&f)]);
    let r = triage_start(&mut c).unwrap().unwrap_err();
    assert_eq!(
        r[0].why,
        "the engine's arguments did not reach the binary as one JSON object: they are [1], not an object. Nothing ran — their hand-off garbled them, not the caller: launch the run again."
    );
    let mut missing: crate::triage::StartCommand =
        parsed(&["--engine-args", "/nonexistent/args.json"]);
    triage_start(&mut missing).unwrap_err();
}

#[test]
fn a_triage_start_reads_the_engines_lists_over_its_defaults() {
    let f = args_file(
        r#"{"report":"/r.md","priorLedger":[{"stable_id":"a::b::c","verdict":"reject"}],"priorDecisions":[{"kind":"decision","title":"t","scope":"src"}]}"#,
    );
    let mut c: crate::triage::StartCommand =
        parsed(&["--run-dir", "/runs/t", "--engine-args", path_of(&f)]);
    triage_start(&mut c).unwrap().unwrap();
    let o = crate::triage::options(&c.start).unwrap();
    assert_eq!(
        o.args.prior_ledger,
        [serde_json::json!({ "stable_id": "a::b::c", "verdict": "reject" })],
        "the engine's prior ledger, not the empty default"
    );
    assert_eq!(
        o.args.prior_decisions,
        Some(Ok(
            serde_json::json!([{ "kind": "decision", "title": "t", "scope": "src" }])
        )),
        "the engine's records, not none"
    );
}

#[test]
fn an_audit_start_reads_the_engines_records_over_its_flag() {
    let f = args_file(r#"{"dimensions":false,"priorDecisions":[{"kind":"rule","title":"r"}]}"#);
    let mut c: crate::audit::StartCommand =
        parsed(&["--run-dir", "/runs/a", "--engine-args", path_of(&f)]);
    audit_start(&mut c).unwrap().unwrap();
    let o = crate::audit::options(&c.start).unwrap();
    assert_eq!(
        o.args.prior_decisions,
        Some(Ok(serde_json::json!([{ "kind": "rule", "title": "r" }])))
    );
}

#[test]
fn a_resume_of_the_audit_or_the_triage_given_another_run_than_its_arguments_is_a_garbled_hand_off()
{
    let resume = args_file(r#"{"run":"/r"}"#);
    let audit: Resumed<crate::audit::SubmitArgs> = parsed(&[
        "--run",
        "/other",
        "--resume",
        "--engine-args",
        path_of(&resume),
    ]);
    let r = audit_resume(&audit).unwrap().unwrap_err();
    assert_eq!(
        r[0].why,
        r#"audit: its arguments name run="/r", not the run `craft audit submit` was given ("/other"). Nothing ran — the hand-off garbled the command or its arguments, not the caller."#
    );
    assert_eq!(r[0].class, craft_step::claude::args::UNREAD_CLASS);
    let triage: Resumed<crate::triage::SubmitArgs> = parsed(&[
        "--run",
        "/other",
        "--resume",
        "--engine-args",
        path_of(&resume),
    ]);
    let r = triage_resume(&triage).unwrap().unwrap_err();
    assert_eq!(
        r[0].why,
        r#"triage-findings: its arguments name run="/r", not the run `craft triage submit` was given ("/other"). Nothing ran — the hand-off garbled the command or its arguments, not the caller."#
    );
    assert_eq!(r[0].class, craft_step::claude::args::UNREAD_CLASS);
}

/// Each flag `T` takes, by id, beside `--engine-args`: refused as a conflict when the table names
/// it, and the table names every flag but the driver's own — a flag added later without its
/// conflict fails here, not by being overwritten.
fn conflicts_each<T: clap::Args + std::fmt::Debug>(stand_for: &[(&str, &[&str])], own: &[&str]) {
    use clap::CommandFactory;
    for (id, flag) in stand_for {
        let argv = ["craft", "--engine-args", "-"].iter().chain(flag.iter());
        let e = Cli::<T>::try_parse_from(argv).expect_err(id);
        assert_eq!(
            e.kind(),
            clap::error::ErrorKind::ArgumentConflict,
            "{id}: {e}"
        );
    }
    let mut taken: Vec<String> = Cli::<T>::command()
        .get_arguments()
        .map(|a| a.get_id().to_string())
        .filter(|id| id != "help" && id != "engine_args" && !own.contains(&id.as_str()))
        .collect();
    taken.sort();
    let mut table: Vec<String> = stand_for.iter().map(|(id, _)| (*id).to_owned()).collect();
    table.sort();
    assert_eq!(
        taken, table,
        "every flag the engine's arguments stand for conflicts"
    );
}

#[test]
fn every_flag_a_review_starts_engine_arguments_stand_for_is_refused_beside_them() {
    conflicts_each::<crate::steps::StartCommand>(
        &[
            ("cwd", &["--cwd=/w"]),
            ("base", &["--base=main"]),
            ("depth", &["--depth=light"]),
            ("fresh", &["--fresh"]),
            ("delta", &["--delta"]),
            ("full_every", &["--full-every=2"]),
            ("strict", &["--strict"]),
            ("all_lenses", &["--all-lenses"]),
            ("prior_decisions", &["--prior-decisions=f"]),
            ("no_recall", &["--no-recall"]),
            ("recall_degraded", &["--recall-degraded=x"]),
            ("no_gate", &["--no-gate"]),
            ("gate_from", &["--gate-from=/g"]),
            ("extra_lenses", &["--extra-lenses=a"]),
            ("unit_scope", &["--unit-scope"]),
            ("path", &["--path=a"]),
            ("comment", &["--comment"]),
            ("optional", &["--optional=all"]),
            ("nested", &["--nested"]),
            ("pr", &["--pr=3"]),
            ("via", &["--record=1.0.0", "--via=x"]),
        ],
        &[
            "run_dir",
            "craft_root",
            "lens_agents",
            "runs",
            "record",
            "record_root",
            "paged",
        ],
    );
}

#[test]
fn every_flag_an_audit_starts_engine_arguments_stand_for_is_refused_beside_them() {
    conflicts_each::<crate::audit::StartCommand>(
        &[
            ("cwd", &["--cwd=/w"]),
            ("path", &["--path=a"]),
            ("batch_bytes", &["--batch-bytes=9"]),
            ("lens_agents", &["--lens-agents=2"]),
            ("no_gate", &["--no-gate"]),
            ("no_dimensions", &["--no-dimensions"]),
            ("prior_decisions", &["--prior-decisions=f"]),
            ("no_recall", &["--no-recall"]),
            ("recall_degraded", &["--recall-degraded=x"]),
        ],
        &[
            "run_dir",
            "craft_root",
            "record",
            "record_root",
            "gate_budget",
        ],
    );
}

#[test]
fn every_flag_a_triage_starts_engine_arguments_stand_for_is_refused_beside_them() {
    conflicts_each::<crate::triage::StartCommand>(
        &[
            ("report", &["--report=/r.md"]),
            ("pr", &["--pr=7"]),
            ("base", &["--base=HEAD"]),
            ("pr_base", &["--pr-base=main"]),
            ("repo", &["--repo=/w"]),
            ("prior_ledger", &["--prior-ledger=f"]),
            ("prior_decisions", &["--prior-decisions=f"]),
            ("no_recall", &["--no-recall"]),
            ("recall_degraded", &["--recall-degraded=x"]),
        ],
        &["cwd", "run_dir", "record", "record_root", "craft_root"],
    );
}

#[test]
fn every_flag_the_gates_engine_arguments_stand_for_is_refused_beside_them() {
    conflicts_each::<crate::steps::GateArgs>(
        &[("cwd", &["--cwd=/w"]), ("base", &["--base=x"])],
        &["dir"],
    );
}
