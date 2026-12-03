//! A stopped audit and a stopped review filed from their directories, a run with no directory
//! keyed to the repository named, and the command's arguments.

use std::path::Path;

use serde_json::{Value, json};

use super::super::{Cause, Kind, UnfinishedArgs, filed_by};
use super::{args, rows, store_of};

pub(crate) fn audit(dir: &Path, repo: &Path, phase: craft_audit::state::Phase) {
    let s = craft_audit::state::AuditState {
        version: craft_audit::state::STATE_VERSION,
        cwd: repo.to_path_buf(),
        args: craft_audit::state::Args {
            craft_version: "0.62.0".into(),
            record: Some(craft_audit::state::Recording::default()),
            runtime: Some("codex".into()),
            ..craft_audit::state::Args::default()
        },
        scout: craft_audit::scout::Scouted::default(),
        gate: craft_review::gate::Gate::default(),
        seeds: Vec::new(),
        gate_cut: false,
        phase,
        pass: 2,
        tasks: Vec::new(),
        degraded: Vec::new(),
        notes: Vec::new(),
        stopped: None,
        dimensions: None,
        memory: None,
        recovered_stop: false,
    };
    craft_audit::state::save(dir, &s).unwrap();
}

fn landed(got: &Value) -> Value {
    serde_json::from_str(&std::fs::read_to_string(got["file"].as_str().unwrap()).unwrap()).unwrap()
}

#[test]
fn a_stopped_audit_files_under_its_directory_when_it_kept_no_identity_and_a_finished_one_files_none()
 {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = store_of(store.path());
    let a = args(Some(dir.path()));
    audit(dir.path(), repo.path(), craft_audit::state::Phase::Done);
    assert_eq!(
        filed_by(Kind::Audit, &a, &w).unwrap()["filed"],
        json!(false)
    );
    audit(dir.path(), repo.path(), craft_audit::state::Phase::Verify);
    let rec = landed(&filed_by(Kind::Audit, &a, &w).unwrap());
    assert_eq!(
        (&rec["name"], &rec["runtime"]),
        (&json!("audit"), &json!("codex"))
    );
    let named = format!("{}#unfinished-", dir.path().display());
    assert!(
        rec["filingId"].as_str().unwrap().starts_with(&named),
        "{rec}"
    );
    let leaf = repo
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let project = rows(store.path())[0]["project"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        project.ends_with(&leaf),
        "keyed to the state's repository: {project}"
    );
}

#[test]
fn a_stopped_review_files_its_segment_once_through_its_own_filing() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    std::fs::write(dir.path().join("state.json"), "{}").unwrap();
    let w = store_of(store.path());
    let ctx = craft_review::filing::Ctx {
        repo: repo.path().display().to_string(),
        root: Some(String::new()),
        craft_version: "0.62.0".into(),
        ..craft_review::filing::Ctx::default()
    };
    let step = json!({"run": dir.path(), "done": false, "tasks": [], "phase": "scout"});
    craft_review::filing::open(dir.path(), ctx, "", &step, &w);
    let a = args(Some(dir.path()));
    let got = filed_by(Kind::Review, &a, &w).unwrap();
    assert_eq!(got, json!({"filed": true, "lost": []}));
    let index = rows(store.path());
    assert_eq!(index.len(), 1, "{index:?}");
    assert_eq!(index[0]["verdict"], json!("INCOMPLETE"));
    let again = filed_by(Kind::Review, &a, &w).unwrap();
    assert_eq!(again["filed"], json!(false), "{again}");
    assert_eq!(rows(store.path()).len(), 1);
}

#[test]
fn a_run_with_no_directory_is_keyed_to_the_repository_named() {
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let leaf = repo
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        !std::env::current_dir().unwrap().ends_with(&leaf),
        "the process runs elsewhere than the repository named"
    );
    let keyed = |rec: &Value| {
        let project = rec["project"].as_str().unwrap_or_default();
        assert!(project.ends_with(&leaf), "keyed to --cwd: {rec}");
    };
    let w = store_of(store.path());
    let a = UnfinishedArgs {
        cwd: repo.path().to_path_buf(),
        cause: None,
        refused: Some("an argument value review cannot use was refused, nothing ran".into()),
        output_tokens: None,
        craft_version: Some("0.62.1".into()),
        via: Some("audit".into()),
        ..args(None)
    };
    let got = filed_by(Kind::Review, &a, &w).unwrap();
    assert_eq!(got["filed"], json!(true), "{got}");
    let rec = landed(&got);
    assert_eq!(
        (
            &rec["verdict"],
            &rec["driver"],
            &rec["via"],
            &rec["craftVersion"]
        ),
        (
            &json!("INCOMPLETE (argument refused)"),
            &json!("cli"),
            &json!("audit"),
            &json!("0.62.1")
        )
    );
    assert_eq!(rec["notRun"], json!([a.refused.as_deref().unwrap()]));
    assert!(rec.get("filingId").is_none(), "{rec}");
    keyed(&rec);
    let started = UnfinishedArgs {
        cwd: repo.path().into(),
        ..args(None)
    };
    let rec = landed(&filed_by(Kind::Audit, &started, &w).unwrap());
    assert_eq!(
        (&rec["name"], &rec["verdict"], &rec["craftVersion"]),
        (
            &json!("audit"),
            &json!("INCOMPLETE"),
            &json!(env!("CARGO_PKG_VERSION"))
        )
    );
    assert!(rec.get("driver").is_none(), "{rec}");
    keyed(&rec);
}

#[test]
fn the_command_takes_one_reason_and_a_directory_or_a_repository() {
    use clap::Parser;
    #[derive(clap::Parser)]
    struct Cmd {
        #[command(flatten)]
        a: UnfinishedArgs,
    }
    let parse = |v: &[&str]| Cmd::try_parse_from(std::iter::once("x").chain(v.iter().copied()));
    assert!(parse(&["--run", "/r"]).is_err(), "no reason");
    assert!(parse(&["--run", "/r", "--cause", "step", "--refused", "c"]).is_err());
    assert!(parse(&["--run", "/r", "--cwd", "/x", "--cause", "step"]).is_err());
    let ok = parse(&["--run", "/r", "--cause", "rounds"]).unwrap();
    assert_eq!(ok.a.cause, Some(Cause::Rounds));
    parse(&["--refused", "c", "--cwd", "/x"]).unwrap();
}
