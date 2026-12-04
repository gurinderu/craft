//! A plain native `submit` on a run a recovery marked stopped is refused before the kind's step
//! takes anything: the run is laid out in the kind's own state, which the same submit on the run
//! unmarked advances and saves, so a refusal asked only after the step would be seen taking it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::protocol::Said;
use super::refiled::Refusal;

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

/// `submit` refuses a plain submit on a run `lay` laid out and a recovery marked, taking nothing of
/// the step — no file of the run written —, where the same submit on the run unmarked moves it on.
/// The refusal files the stop again ([`super::refiled`]), but a run laid out here files no record
/// (no telemetry, or no `--record`), so nothing is filed: that filing is held by `refiled`'s tests.
/// A resume of the marked run goes on to the kind's step: with `resume_moves`, it moves the run on
/// and clears the mark; else only that it is not refused is held — the kind's step may fail on
/// what the bare layout lacks (a review's repository), and whether it clears the mark is the
/// kind's own tests' to hold.
pub(crate) fn refuses_a_marked_run(
    lay: impl Fn(&Path, &Path),
    submit: impl Fn(&Path, &Said) -> anyhow::Result<serde_json::Value>,
    resume_moves: bool,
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
    let laid = std::fs::read(run.path().join("state.json")).unwrap();
    craft_step::recovered::mark(run.path(), "limit").unwrap();
    let before = files(run.path());
    let e = submit(run.path(), &Said::default()).unwrap_err();
    let refusal = e.downcast_ref::<Refusal>();
    assert!(refusal.is_some_and(|r| r.refused.0 == run.path()), "{e:#}");
    assert!(files(run.path()) == before, "nothing was taken");
    assert!(craft_step::recovered::marked(run.path()), "the mark stands");
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    if !resume_moves {
        if let Err(e) = submit(run.path(), &resume) {
            assert!(
                e.downcast_ref::<Refusal>().is_none(),
                "a resume goes on: {e:#}"
            );
        }
        return;
    }
    submit(run.path(), &resume).expect("a resume goes on");
    assert!(
        !craft_step::recovered::marked(run.path()),
        "the resume clears the mark"
    );
    assert_ne!(
        std::fs::read(run.path().join("state.json")).unwrap(),
        laid,
        "the resume moves the run on and saves it"
    );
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

/// A plain submit refused on a run of the kind `lay` laid out and a recovery marked files its stop
/// again as that kind: on a run that files no record it says the kind's own reason (`why`), never
/// another kind's or a lost filing.
pub(crate) fn refiles_as_its_kind(
    lay: impl Fn(&Path, &Path),
    submit: impl Fn(&Path, &Said) -> anyhow::Result<serde_json::Value>,
    why: &str,
) {
    let (run, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    lay(run.path(), repo.path());
    craft_step::recovered::mark(run.path(), "step").unwrap();
    let e = submit(run.path(), &Said::default()).unwrap_err();
    let got = &e.downcast_ref::<Refusal>().expect("refused").filed;
    assert!(got.lost.is_empty(), "{got:?}");
    assert_eq!(
        got.line,
        format!("No INCOMPLETE record of the stop was filed now: {why}."),
        "{got:?}"
    );
}
