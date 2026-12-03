//! A plain native `submit` on a run a recovery marked stopped is refused before the kind's step
//! takes anything: the run is laid out in the kind's own state, which the same submit on the run
//! unmarked advances and saves, so a refusal asked only after the step would be seen taking it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::protocol::Said;
use crate::observed::fence::Refused;

/// Every file under `dir` but the run's lock with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let lock = craft_step::claude::lock::file(dir);
    let mut all = BTreeMap::new();
    let mut left = vec![dir.to_path_buf()];
    while let Some(d) = left.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
            } else if path != lock {
                all.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    all
}

/// `submit` refuses a plain submit on a run `lay` laid out and a recovery marked, taking nothing —
/// no file of the run written, no record filed —, where the same submit on the run unmarked moves
/// it on; a resume of the marked run goes on to the kind's step.
pub(crate) fn refuses_a_marked_run(
    lay: impl Fn(&Path, &Path),
    submit: impl Fn(&Path, &Said) -> anyhow::Result<serde_json::Value>,
) {
    let repo = tempfile::tempdir().unwrap();
    let twin = tempfile::tempdir().unwrap();
    lay(twin.path(), repo.path());
    let laid = std::fs::read(twin.path().join("state.json")).unwrap();
    submit(twin.path(), &Said::default()).expect("an unmarked run takes a plain submit");
    assert_ne!(
        std::fs::read(twin.path().join("state.json")).unwrap(),
        laid,
        "the plain submit moves the unmarked run on and saves it"
    );
    let run = tempfile::tempdir().unwrap();
    lay(run.path(), repo.path());
    craft_step::recovered::mark(run.path()).unwrap();
    let before = files(run.path());
    let e = submit(run.path(), &Said::default()).unwrap_err();
    let refused = e.downcast_ref::<Refused>();
    assert!(refused.is_some_and(|r| r.0 == run.path()), "{e:#}");
    assert!(files(run.path()) == before, "nothing was taken");
    assert!(craft_step::recovered::marked(run.path()), "the mark stands");
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    if let Err(e) = submit(run.path(), &resume) {
        assert!(
            e.downcast_ref::<Refused>().is_none(),
            "a resume goes on: {e:#}"
        );
    }
}

/// A review standing in its verify phase with nothing left to verify.
pub(crate) fn review(dir: &Path, repo: &Path) {
    let run: craft_review::state::RunState = serde_json::from_value(json!({
        "version": craft_review::state::STATE_VERSION,
        "context": {"repo": repo, "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "verify", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    craft_review::state::save(dir, &run).unwrap();
}

/// A triage standing in its validate phase, started without `--record`.
pub(crate) fn triage(dir: &Path, repo: &Path) {
    crate::unfinished::tests::triage(dir, repo, craft_triage::run::Phase::Validate, false);
}

/// An audit standing in its lens phase, started without `--record`.
pub(crate) fn audit(dir: &Path, repo: &Path) {
    crate::unfinished::tests::kinds::audit(dir, repo, craft_audit::state::Phase::Lens);
    let mut s = craft_audit::state::load(dir).unwrap();
    s.args.record = None;
    craft_audit::state::save(dir, &s).unwrap();
}

/// A kind's own `refiled` files the stop of a run `lay` laid out as that kind: on a run that files
/// no record it says the kind's own reason (`why`), never another kind's or a lost filing.
pub(crate) fn refiles_as_its_kind(
    lay: impl Fn(&Path, &Path),
    refiled: impl Fn(&Path) -> super::refiled::Refiled,
    why: &str,
) {
    let (run, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    lay(run.path(), repo.path());
    let got = refiled(run.path());
    assert!(got.lost.is_empty(), "{got:?}");
    assert_eq!(
        got.line,
        format!("No INCOMPLETE record of the stop was filed now: {why}."),
        "{got:?}"
    );
}
