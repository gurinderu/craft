//! The native loop over a real review's state, a step's response lost and the run recovered by
//! `craft review recover`'s own code ([`crate::recover`]) into a real run store, as the review's
//! own driver builds its arguments: a resume lost is recovered as a submit lost is — its stop
//! filed once and marked, no second record when one landed already (realm @nick/craft, node #883);
//! a run the binary finished ends on its finished step, its record filed again once when it did
//! not land, or unrecorded when it kept no step — never a status the loop cannot read.
use craft_review::filing::{Call, Ctx, Host, StopCause, UNFINISHED, WriteError, Writer};

use super::*;
use crate::unfinished::tests::{rows, store_of};

/// Every submit's response lost, and the review's real recovery filing into `store`.
struct Real<'a> {
    inner: Fake,
    store: &'a Path,
    /// The plugin root the driver files through, as `craft review run` names it.
    root: Option<PathBuf>,
}

impl Protocol for Real<'_> {
    type Life = crate::run::protocol::Review;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, _: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        Err(anyhow::anyhow!("lost step response").into())
    }
    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        crate::recover::review_ending(
            &crate::run::protocol::review_told(self.root.as_deref(), run, seen),
            &store_of(self.store),
            held,
        )
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        panic!("the recovery files the stop, never the loop")
    }
}

/// A store that takes no write.
struct Down;

impl Writer for Down {
    fn write(&self, _: &Call<'_>) -> Result<Value, WriteError> {
        Err(WriteError::Broken("the store is down".into()))
    }
}

/// A review in `run` over `repo` standing in `phase`, `verdict` its own, its filing opened through
/// `w` — none, a run that files no record.
pub(super) fn laid(
    run: &Path,
    repo: &Path,
    w: Option<&dyn Writer>,
    phase: &str,
    verdict: Option<&str>,
) {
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
    if let Some(w) = w {
        craft_review::filing::open(run, ctx, "", &pending, w);
    }
}

/// A review in `run` the binary finished with `Approve` whose record the store did not take.
pub(super) fn finished_unfiled(run: &Path, repo: &Path) {
    laid(run, repo, Some(&Down), "done", Some("Approve"));
    let done = json!({"run": run, "done": true, "verdict": "Approve", "line": "Approve",
        "report": run.join("report.md"), "findings": [], "notRun": []});
    let host = Host {
        agents: Some(1),
        output_tokens: None,
        output_tokens_scope: None,
        resume: false,
        session: String::new(),
    };
    let said = craft_review::filing::submitted(run, &done, &host, Vec::new(), &Down).unwrap();
    assert_eq!(said["record"], json!("failed"), "{said}");
}

#[tokio::test]
async fn a_lost_review_resume_is_recovered_its_stop_filed_once_and_marked() {
    // A stop whose record landed already (filed by an earlier driver) files no second one.
    for landed in [false, true] {
        let bench = Bench::new(HostKind::Codex);
        let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let run = bench.path("run");
        laid(
            &run,
            repo.path(),
            Some(&store_of(store.path())),
            "verify",
            None,
        );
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
            root: None,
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

#[tokio::test]
async fn a_lost_submit_of_a_review_the_binary_finished_ends_on_its_step_its_record_filed_once() {
    let bench = Bench::new(HostKind::Codex);
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = bench.path("run");
    finished_unfiled(&run, repo.path());
    let real = Real {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        store: store.path(),
        root: None,
    };
    let a = bench.drive(&real).await;
    assert!(a.finished, "{}", a.text);
    let step = a.step.as_ref().unwrap();
    assert_eq!(
        (&step["verdict"], &step["filing"]["record"]),
        (&json!("Approve"), &json!("filed")),
        "the record filed again, the run ended on its step: {step}"
    );
    assert_eq!(rows(store.path()).len(), 1);
    // Lost again, on a resume: the record stands, none filed beside it.
    let again = bench.drive_from(&real, Some(&run)).await;
    assert!(again.finished, "{}", again.text);
    assert_eq!(rows(store.path()).len(), 1, "filed once");
    assert!(
        !craft_step::recovered::marked(&run),
        "a finished run is not marked"
    );
}

#[tokio::test]
async fn a_lost_submit_of_a_review_finished_with_no_step_kept_is_unrecorded() {
    let bench = Bench::new(HostKind::Codex);
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = bench.path("run");
    laid(&run, repo.path(), None, "done", Some("Block"));
    let real = Real {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        store: store.path(),
        root: None,
    };
    let a = bench.drive(&real).await;
    assert!(!a.finished, "{}", a.text);
    assert!(
        a.text
            .contains("the craft binary finished the run (Block; its report is ")
            && a.text
                .contains("but kept no finished step to file its record from"),
        "{}",
        a.text
    );
    assert!(rows(store.path()).is_empty(), "nothing filed");
    assert!(!craft_step::recovered::marked(&run), "nothing marked");
}

#[tokio::test]
async fn a_finished_review_refiled_after_a_lost_submit_is_filed_through_the_driver_s_plugin_root() {
    let bench = Bench::new(HostKind::Codex);
    let (repo, store, root) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    std::fs::create_dir_all(root.path().join(".claude-plugin")).unwrap();
    std::fs::write(root.path().join(".claude-plugin/plugin.json"), "{}").unwrap();
    let run = bench.path("run");
    finished_unfiled(&run, repo.path());
    let real = Real {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        store: store.path(),
        root: Some(root.path().to_path_buf()),
    };
    let a = bench.drive(&real).await;
    assert!(a.finished, "{}", a.text);
    assert_eq!(rows(store.path()).len(), 1);
    // The run, started knowing no root, is filed through the one its driver names from now on.
    let filing: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("filing.json")).unwrap()).unwrap();
    assert_eq!(
        filing["ctx"]["root"],
        json!(root.path().display().to_string()),
        "{filing}"
    );
}
