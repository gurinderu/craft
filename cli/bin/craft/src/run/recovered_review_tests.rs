//! The native loop over a real review's state, a step's response lost and the run recovered by
//! `craft review recover`'s own code ([`crate::recover`]) into a real run store, as the review's
//! own driver builds its arguments: a resume lost is recovered as a submit lost is — its stop
//! filed once and marked, no second record when one landed already (realm @nick/craft, node #883).
use craft_review::filing::{Ctx, StopCause, UNFINISHED};

use super::*;
use crate::unfinished::tests::{rows, store_of};

/// Every submit's response lost, and the review's real recovery filing into `store`.
struct Real<'a> {
    inner: Fake,
    store: &'a Path,
}

impl Protocol for Real<'_> {
    type Life = crate::run::protocol::Review;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.inner.start(cancel)
    }
    fn submit(&self, _: &Path, said: &Said) -> Result<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        bail!("lost step response")
    }
    fn recover(&self, run: &Path, seen: &Seen<'_>) -> Result<Value> {
        crate::recover::review_ending(
            &crate::run::protocol::review_told(None, run, seen),
            &store_of(self.store),
        )
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        panic!("the recovery files the stop, never the loop")
    }
}

/// A review in `run` over `repo` standing in `phase`, recording into `store`; `verdict` its own.
pub(super) fn laid(run: &Path, repo: &Path, store: &Path, phase: &str, verdict: Option<&str>) {
    std::fs::create_dir_all(run).unwrap();
    let state: craft_review::state::RunState = serde_json::from_value(json!({
        "version": craft_review::state::STATE_VERSION,
        "context": {"repo": repo, "base": "b", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "b", "mergeBase": "m", "head": "h", "dirty": false, "files": [], "stat": "", "log": ""},
        "tracks": [], "light": false, "delta": false, "phase": phase, "tasks": [], "verdict": verdict,
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": [], "chain": {"round": 1}
    }))
    .unwrap();
    craft_review::state::save(run, &state).unwrap();
    let ctx = Ctx {
        repo: repo.display().to_string(),
        root: Some(String::new()),
        craft_version: "9.9.9".into(),
        ..Ctx::default()
    };
    let pending = json!({"run": run, "done": false, "tasks": [], "phase": "verify"});
    craft_review::filing::open(run, ctx, "", &pending, &store_of(store));
}

#[tokio::test]
async fn a_lost_review_resume_is_recovered_its_stop_filed_once_and_marked() {
    // A stop whose record landed already (filed by an earlier driver) files no second one.
    for landed in [false, true] {
        let bench = Bench::new(HostKind::Codex);
        let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let run = bench.path("run");
        laid(&run, repo.path(), store.path(), "verify", None);
        let lines = [UNFINISHED, StopCause::Start.note()];
        if landed {
            assert_eq!(
                craft_review::filing::unfinished(&run, &lines, &store_of(store.path())),
                Some(Vec::new())
            );
        }
        let real = Real {
            inner: bench.fake(vec![Spec("a", "do a", None)]),
            store: store.path(),
        };
        let a = bench.drive_from(&real, Some(&run)).await;
        assert!(!a.finished, "{landed}: {}", a.text);
        assert!(
            a.text.contains(
                "review stopped (the binary reports round 1, phase verify): lost step response."
            ),
            "{landed}: {}",
            a.text
        );
        let records = rows(store.path());
        assert_eq!(
            records.len(),
            1,
            "{landed}: one record of one stop: {records:?}"
        );
        let mark = craft_step::recovered::read(&run);
        assert_eq!(
            mark.as_ref().and_then(|m| m.cause()),
            Some("step"),
            "{landed}: the recovery marked the stop"
        );
        let submits = real.inner.submits.borrow();
        assert!(
            submits.len() == 1 && submits[0].resume,
            "{landed}: the lost resume alone, nothing after it: {submits:?}"
        );
    }
}
