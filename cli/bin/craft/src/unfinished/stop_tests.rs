//! A triage's and an audit's stop on the host's limit filed INCOMPLETE by the submit that kept it,
//! for its cause, once however often that stop is met again; a step with no such stop files
//! nothing (realm @nick/craft, node #946).

use std::path::Path;

use craft_review::filing::{StopCause, UNFINISHED};
use serde_json::{Value, json};

use super::{FILING, filed_on};
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of, triage};

/// A `kind` run in `dir` short of its end that files a record: a triage's, else an audit's.
fn standing(kind: Kind, dir: &Path, repo: &Path) {
    if kind == Kind::Triage {
        triage(dir, repo, craft_triage::run::Phase::Validate, true);
    } else {
        crate::unfinished::tests::kinds::audit(dir, repo, craft_audit::state::Phase::Lens);
    }
}

fn stopped(dir: &Path, text: &str) -> Value {
    json!({"run": dir, "done": true, "stopped": {"cause": "limit", "text": text}})
}

/// The `notRun` of each INCOMPLETE record in `store`.
fn not_run(store: &Path) -> Vec<Value> {
    let mut found = Vec::new();
    let mut left = vec![store.to_path_buf()];
    while let Some(d) = left.pop() {
        for path in std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                left.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                let rec: Value = serde_json::from_str(&text).unwrap_or_default();
                if rec["verdict"] == json!("INCOMPLETE") {
                    found.push(rec["notRun"].clone());
                }
            }
        }
    }
    found
}

#[test]
fn a_stop_on_the_limit_is_filed_once_for_its_cause_however_often_it_is_met() {
    for kind in [Kind::Triage, Kind::Audit] {
        for (text, cause) in [
            ("You've hit your usage limit.", StopCause::Limit),
            (
                &format!("{}: 429", craft_step::stop::RATE_GIVE_UP) as &str,
                StopCause::Rate,
            ),
        ] {
            let (dir, repo, store) = (
                tempfile::tempdir().unwrap(),
                tempfile::tempdir().unwrap(),
                tempfile::tempdir().unwrap(),
            );
            standing(kind, dir.path(), repo.path());
            let w = store_of(store.path());
            let mut step = stopped(dir.path(), text);
            filed_on(kind, dir.path(), &mut step, &w);
            assert_eq!(step[FILING]["filed"], json!(true), "{kind:?}: {step}");
            assert_eq!(
                not_run(store.path()),
                [json!([UNFINISHED, cause.note()])],
                "{kind:?} {cause:?}"
            );
            // The same stop met again — the limit said again on the run it holds — files none.
            let mut again = stopped(dir.path(), text);
            filed_on(kind, dir.path(), &mut again, &w);
            assert_eq!(rows(store.path()).len(), 1, "{kind:?}: {again}");
            assert_eq!(
                again[FILING]["file"], step[FILING]["file"],
                "{kind:?}: {again}"
            );
        }
    }
}

#[test]
fn a_step_with_no_stop_on_the_limit_files_nothing() {
    for kind in [Kind::Triage, Kind::Audit] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        standing(kind, dir.path(), repo.path());
        let w = store_of(store.path());
        for step in [
            json!({"run": dir.path(), "done": false, "tasks": []}),
            json!({"run": dir.path(), "done": true, "stopped": {"cause": "deaths", "text": "x"}}),
        ] {
            let mut step = step;
            let before = step.clone();
            filed_on(kind, dir.path(), &mut step, &w);
            assert_eq!(step, before, "{kind:?}");
        }
        assert!(rows(store.path()).is_empty(), "{kind:?}");
    }
}

/// The `kind` run in `dir` held at a stop on the limit whose filing never ran — its submit died
/// between the save that kept it and its filing.
fn held_unfiled(kind: Kind, dir: &Path, repo: &Path) {
    standing(kind, dir, repo);
    let stop = Some(craft_step::stop::limit("You've hit your usage limit."));
    if kind == Kind::Triage {
        let mut s = craft_triage::state::load(dir).unwrap();
        s.stopped = stop;
        craft_triage::state::save(dir, &s).unwrap();
    } else {
        let mut s = craft_audit::state::load(dir).unwrap();
        s.stopped = stop;
        craft_audit::state::save(dir, &s).unwrap();
    }
}

#[test]
fn a_resume_files_the_held_stop_its_submit_never_filed_once_and_a_run_holding_none_files_nothing() {
    for kind in [Kind::Triage, Kind::Audit] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        standing(kind, dir.path(), repo.path());
        assert!(
            super::filed_held(kind, dir.path(), &w).is_none(),
            "{kind:?}"
        );
        held_unfiled(kind, dir.path(), repo.path());
        // The held stop is filed before the step runs: a step that dies leaves it filed.
        let resumed = super::stepped_on((kind, dir.path(), true), &w, || {
            assert_eq!(
                rows(store.path()).len(),
                1,
                "{kind:?}: filed before the step"
            );
            Ok(json!({"run": dir.path(), "done": false, "tasks": []}))
        })
        .unwrap();
        assert_eq!(
            not_run(store.path()),
            [json!([UNFINISHED, StopCause::Limit.note()])],
            "{kind:?}: {resumed}"
        );
        // A plain submit files nothing held; the held stop met again files no second record.
        super::stepped_on((kind, dir.path(), false), &w, || Ok(json!({}))).unwrap();
        super::filed_held(kind, dir.path(), &w).unwrap();
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}");
    }
}

/// A store that refuses every write.
struct Refusing;

impl craft_review::filing::Writer for Refusing {
    fn write(
        &self,
        _: &craft_review::filing::Call<'_>,
    ) -> Result<Value, craft_review::filing::WriteError> {
        Err(craft_review::filing::WriteError::Broken(
            "read-only store".into(),
        ))
    }
}

/// A resume whose step fails after its filing of the held stop said something carries what that
/// filing did in its error — landed, or what it lost —, never dropping it; one that filed nothing
/// new carries nothing (realm @nick/craft, node #946).
#[test]
fn a_resume_whose_step_fails_carries_what_its_filing_of_the_held_stop_did() {
    for kind in [Kind::Triage, Kind::Audit] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        held_unfiled(kind, dir.path(), repo.path());
        let failing = || anyhow::bail!("refused");
        let lost = super::stepped_on((kind, dir.path(), true), &Refusing, failing).unwrap_err();
        let said = lost.downcast_ref::<super::FiledBefore>().unwrap();
        assert_eq!(said.line, craft_step::unfinished::NOT_LANDED, "{kind:?}");
        assert!(
            format!("{lost:#}").contains("read-only store"),
            "{kind:?}: {lost:#}"
        );
        let w = store_of(store.path());
        let landed = super::stepped_on((kind, dir.path(), true), &w, failing).unwrap_err();
        let said = landed.downcast_ref::<super::FiledBefore>().unwrap();
        assert_eq!(said.line, craft_step::unfinished::IN_STORE, "{kind:?}");
        assert_eq!(format!("{landed:#}").matches("refused").count(), 1);
        // The stop's record stands now: a resume refused again carries nothing new.
        let again = super::stepped_on((kind, dir.path(), true), &w, failing).unwrap_err();
        assert!(
            again.downcast_ref::<super::FiledBefore>().is_none(),
            "{again:#}"
        );
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}");
    }
}

/// A resume that goes on after its filing of the held stop came back waiting in a conflicting
/// filing intent says it waits, with the store's remedy, in the step's telemetry; one that landed
/// adds nothing (realm @nick/craft, node #946).
#[test]
fn a_waiting_filing_before_the_step_is_said_in_its_telemetry() {
    let waiting = json!({"filed": false, "lost": [], "why": "waits at /s/x.json: run `jq . /s/x.json`", "pending": "/s/x.json"});
    let mut step = json!({"run": "/r", "done": false, "tasks": []});
    super::noted(&mut step, &waiting);
    assert_eq!(
        step["filing"]["lost"],
        json!([format!(
            "{} — waits at /s/x.json: run `jq . /s/x.json`",
            craft_store::lost::RECORD_WAITS
        )])
    );
    let mut landed = json!({"run": "/r", "done": false, "tasks": []});
    super::noted(&mut landed, &json!({"filed": true, "lost": []}));
    assert!(landed.get("filing").is_none(), "{landed}");
}

/// A filing of the held stop whose write was lost says so in the step's telemetry, after what the
/// step's own filing lost, never in its place; one that filed nothing with no loss adds nothing
/// (realm @nick/craft, node #946).
#[test]
fn a_lost_write_before_the_step_is_said_beside_the_step_s_own_losses() {
    let lost = json!({"filed": false, "lost": ["the run record — read-only store"]});
    let mut bare = json!({"run": "/r", "done": false, "tasks": []});
    super::noted(&mut bare, &lost);
    assert_eq!(
        bare["filing"]["lost"],
        json!(["the run record — read-only store"])
    );
    let mut step = json!({"run": "/r", "done": false, "tasks": [],
        "filing": {"record": "failed", "lost": ["the step's own — gone"]}});
    super::noted(&mut step, &lost);
    assert_eq!(
        step["filing"],
        json!({"record": "failed",
            "lost": ["the step's own — gone", "the run record — read-only store"]})
    );
    let mut none = json!({"run": "/r", "done": false, "tasks": []});
    super::noted(
        &mut none,
        &json!({"filed": false, "lost": [], "why": "the run files no record"}),
    );
    assert!(none.get("filing").is_none(), "{none}");
}
