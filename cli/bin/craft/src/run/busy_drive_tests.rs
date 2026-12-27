//! A submit or a resume that never ran because another process held the run's lock past the wait
//! ([`crate::run::lock::Busy`]) is no lost step: the run is not recovered — no status read, no
//! INCOMPLETE record, no stop mark — and the answer says another process holds it and how to try
//! again, whatever the kind.
use std::marker::PhantomData;

use craft_step::handoff::HandoffError;

use super::*;
use crate::run::lock::{BUSY_EXIT, Busy, Waiting, busy_printed, locked, not_held, submitting};
use crate::run::protocol::Lifecycle;
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of};

/// How long the steps of these tests wait for another holder of the run's lock.
const SHORT: Duration = Duration::from_millis(100);

/// The run's lock in `run` held by another past the wait, as the lock says it.
fn busy(run: &Path) -> anyhow::Error {
    not_held(
        run,
        HandoffError::Busy {
            path: craft_step::claude::lock::file(run),
            source: std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "another step held it for over 45s",
            ),
        },
    )
}

#[test]
fn only_a_lock_held_past_the_wait_is_a_busy_run() {
    let run = Path::new("/r");
    let held = busy(run);
    assert!(held.is::<Busy>(), "{held:#}");
    assert_eq!(
        format!("{held:#}"),
        "taking the run's lock in /r: writing /r/host-observed.lock: another step held it for over 45s"
    );
    let broken = not_held(
        run,
        HandoffError::Unwritable {
            path: craft_step::claude::lock::file(run),
            source: std::io::Error::other("read-only"),
        },
    );
    assert!(!broken.is::<Busy>(), "{broken:#}");
    assert_eq!(
        format!("{broken:#}"),
        "taking the run's lock in /r: writing /r/host-observed.lock: read-only"
    );
}

/// [`Fake`]'s start, then every submit refused for a run another process holds.
struct Held<L> {
    inner: Fake,
    recovered: std::cell::Cell<bool>,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Held<L> {
    type Life = L;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        Err(busy(run).into())
    }
    fn recover(
        &self,
        _: &Path,
        _: &Seen<'_>,
        _: Option<craft_step::claude::lock::Held>,
    ) -> Result<Value> {
        self.recovered.set(true);
        bail!("a run another process holds is not recovered")
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

async fn a_held_run_is_tried_again_not_recovered<L: Lifecycle>() {
    for resume in [false, true] {
        let bench = Bench::new(HostKind::Codex);
        let f = Held::<L> {
            inner: bench.fake(vec![Spec("a", "do a", None)]),
            recovered: std::cell::Cell::new(false),
            life: PhantomData,
        };
        let run = bench.path("run");
        let a = bench.drive_from(&f, resume.then_some(run.as_path())).await;
        let name = L::NAME;
        assert!(!a.finished, "{name}: {}", a.text);
        let doing = if resume { "resume" } else { "submit its round" };
        for said in [
            format!(
                "{name} could not {doing}: another process holds the run in {} (taking the run's lock in ",
                run.display()
            ),
            "nothing was taken, filed or marked — try again once that process lets the run go"
                .to_owned(),
            format!(
                "`craft {name} run --backend codex --run '{}'`",
                run.display()
            ),
        ] {
            assert!(
                a.text.contains(&said),
                "{name} {resume}: {said}: {}",
                a.text
            );
        }
        assert!(!f.recovered.get(), "{name} {resume}: no recovery is asked");
        assert!(
            f.inner.filed.borrow().is_empty(),
            "{name} {resume}: nothing filed: {:?}",
            f.inner.filed.borrow()
        );
        assert!(
            !craft_step::recovered::marked(&run),
            "{name} {resume}: not marked"
        );
        assert_eq!(f.inner.submits.borrow().len(), 1, "{name} {resume}");
        if name != "review" {
            assert!(
                a.text.contains(crate::run::stepped::BUSY),
                "{name} {resume}: {}",
                a.text
            );
            assert!(!a.text.contains("was established"), "{name}: {}", a.text);
        }
    }
}

#[tokio::test]
async fn a_review_another_process_holds_is_tried_again_not_recovered() {
    a_held_run_is_tried_again_not_recovered::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_triage_another_process_holds_is_tried_again_not_recovered() {
    a_held_run_is_tried_again_not_recovered::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn an_audit_another_process_holds_is_tried_again_not_recovered() {
    a_held_run_is_tried_again_not_recovered::<crate::run::audit::Audit>().await;
}

#[test]
fn a_lock_another_holds_past_the_wait_fails_the_step_as_busy_before_it_runs() {
    let run = tempfile::tempdir().unwrap();
    // Another open handle on the run's lock file holds it.
    let other = craft_step::claude::lock::hold(run.path()).unwrap();
    let _short = Waiting::at_most(SHORT);
    let e = locked(run.path(), || -> Result<()> {
        panic!("a step another holds the run from never runs")
    })
    .unwrap_err();
    assert!(e.is::<Busy>(), "{e:#}");
    assert!(
        format!("{e:#}").ends_with("another step held it for over 1s"),
        "{e:#}"
    );
    drop(other);
    locked(run.path(), || Ok(())).expect("taken once the other lets go");
}

/// A triage's steps through the native driver's own lock: a submit holds it ([`submitting`]) as
/// the triage's driver's does, its step never asked for, and nothing recovers the run.
struct Locked<'a> {
    inner: Fake,
    store: &'a Path,
    recovered: std::cell::Cell<bool>,
    /// Every file of the run as the submit found it.
    before: RefCell<Files>,
}

type Files = std::collections::BTreeMap<PathBuf, Vec<u8>>;

/// Every file under `dir` but the run's lock, with its bytes.
fn files(dir: &Path) -> Files {
    let lock = craft_step::claude::lock::file(dir);
    let mut all = Files::new();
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

impl Protocol for Locked<'_> {
    type Life = crate::run::triage::Triage;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    #[expect(
        clippy::panic_in_result_fn,
        reason = "a step another holds the run from fails the test where it is asked"
    )]
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        *self.before.borrow_mut() = files(run);
        let w = store_of(self.store);
        submitting(run, said.resume, (Kind::Triage, &w), || -> Result<Value> {
            panic!("a submit another holds the run from never runs")
        })
    }
    fn recover(
        &self,
        _: &Path,
        _: &Seen<'_>,
        _: Option<craft_step::claude::lock::Held>,
    ) -> Result<Value> {
        self.recovered.set(true);
        bail!("a run another process holds is not recovered")
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, _: &[&str]) -> Option<Vec<String>> {
        panic!("no review fallback for a triage")
    }
}

#[tokio::test]
async fn a_triage_whose_run_another_holds_past_the_wait_ends_busy_through_the_real_lock() {
    let bench = Bench::new(HostKind::Codex);
    let store = tempfile::tempdir().unwrap();
    let run = bench.path("run");
    // `n` names an agent with no body: the round runs weaker than asked, and says so.
    let f = Locked {
        inner: bench.fake(vec![Spec("n", "do n", Some("nix-reviewer"))]),
        store: store.path(),
        recovered: std::cell::Cell::new(false),
        before: RefCell::default(),
    };
    let other = craft_step::claude::lock::hold(&run).unwrap();
    let _short = Waiting::at_most(SHORT);
    let a = bench.drive(&f).await;
    drop(other);
    assert!(!a.finished, "{}", a.text);
    for said in [
        format!(
            "triage could not submit its round: another process holds the run in {} (taking the run's lock in ",
            run.display()
        ),
        crate::run::stepped::BUSY.to_owned(),
    ] {
        assert!(a.text.contains(&said), "{said}: {}", a.text);
    }
    assert!(!f.recovered.get(), "no recovery is asked");
    assert!(rows(store.path()).is_empty(), "nothing filed");
    assert!(!craft_step::recovered::marked(&run), "not marked");
    // Nothing of the run another process holds is rewritten: the round's pre-dispatch `prepare()`
    // note was already set aside in a file of its own before tasks ran (realm @nick/craft, node
    // #1051), so the busy submit neither duplicates it nor touches the holder's files.
    let after = files(&run);
    let aside = craft_step::noted::left(&run).expect("the round's notes set aside");
    assert!(after.contains_key(&aside), "{aside:?}");
    assert!(
        after == *f.before.borrow(),
        "the run unchanged from how the busy submit found it"
    );
    assert!(
        !craft_step::noted::file(&run).exists(),
        "the holder's file untouched"
    );
    craft_step::noted::snapshot(&run);
    let kept = craft_step::noted::kept(&run).unwrap();
    assert!(
        kept.len() == 1 && kept[0].contains("`nix-reviewer`"),
        "{kept:?}"
    );
    for said in [
        "this round ran weaker than asked, as its notes kept in the run for the resume say: ",
        "`nix-reviewer`",
    ] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
}

/// Notes a busy round set aside reach the state of the resume that takes the run's answers, and
/// are gone once it holds them.
#[test]
fn a_busy_round_s_notes_reach_the_state_of_the_resume_that_takes_its_answers() {
    let (run, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    crate::unfinished::tests::triage(
        run.path(),
        repo.path(),
        craft_triage::run::Phase::Validate,
        true,
    );
    let note = "the round ran `nix-reviewer` on the bare prompt".to_owned();
    craft_step::noted::set_aside(run.path(), std::slice::from_ref(&note)).unwrap();
    // Through the native driver's locked step, which takes the snapshot of what is set aside.
    let store = tempfile::tempdir().unwrap();
    let w = store_of(store.path());
    submitting(run.path(), true, (Kind::Triage, &w), || {
        crate::triage::submit(&crate::triage::SubmitArgs {
            run: run.path().to_path_buf(),
            answers: None,
            degraded: Vec::new(),
            limit: None,
            resume: true,
            abandoned: Vec::new(),
            host_errors: Vec::new(),
            observed: None,
        })
    })
    .unwrap();
    let state = craft_triage::state::load(run.path()).unwrap();
    assert!(state.degraded.contains(&note), "{:?}", state.degraded);
    assert_eq!(
        craft_step::noted::left(run.path()),
        None,
        "taken and forgotten"
    );
}

/// `content/parity/busy-refusal.json`: the busy line and exit the Claude Code drivers read.
fn parity() -> Value {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/parity/busy-refusal.json");
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn a_busy_step_prints_the_line_and_exit_its_driver_reads() {
    let held = parity();
    assert_eq!(held["exit"], json!(BUSY_EXIT), "the exit its driver reads");
    assert_eq!(
        busy_printed(&busy(Path::new("/tmp/run-r"))),
        Some(held["printed"].clone()),
        "the line its driver reads"
    );
    assert_eq!(busy_printed(&anyhow::anyhow!("another failure")), None);
    let broken = not_held(
        Path::new("/r"),
        HandoffError::Unwritable {
            path: PathBuf::from("/r/host-observed.lock"),
            source: std::io::Error::other("read-only"),
        },
    );
    assert_eq!(
        busy_printed(&broken),
        None,
        "a lock that cannot be made is no busy run"
    );
}

#[test]
fn the_claude_code_driver_s_submit_on_a_run_another_holds_is_busy_before_it_takes_anything() {
    let run = tempfile::tempdir().unwrap();
    let other = craft_step::claude::lock::hold(run.path()).unwrap();
    let _short = Waiting::at_most(SHORT);
    for kind in ["review", "triage", "audit"] {
        let e = crate::observed::submit(run.path(), kind, None, false, |_| -> Result<Value> {
            panic!("a submit another holds the run from takes nothing")
        })
        .unwrap_err();
        let printed = busy_printed(&e).unwrap_or_else(|| panic!("{kind}: {e:#}"));
        assert_eq!(
            printed["busy"]["run"],
            json!(run.path().display().to_string()),
            "{kind}: {printed}"
        );
    }
    drop(other);
}

#[test]
fn a_run_command_exits_75_for_a_run_another_holds_and_as_before_otherwise() {
    let answer = |finished| Answer {
        text: String::new(),
        finished,
        says_next: false,
        step: None,
        run: None,
    };
    assert_eq!(crate::run::exit_of(None, &answer(false), true), BUSY_EXIT);
    assert_eq!(crate::run::exit_of(None, &answer(false), false), 1);
    assert_eq!(crate::run::exit_of(None, &answer(true), false), 0);
    assert_eq!(
        crate::run::exit_of(Some(143), &answer(false), true),
        143,
        "a signal's own exit"
    );
}

/// Each kind's run command exits 75 when another process held the run, a submit's or a resume's,
/// through the one function every run command ends by; any other ending as it did.
async fn the_run_command_exits_busy<L: Lifecycle>() {
    for resume in [false, true] {
        let bench = Bench::new(HostKind::Codex);
        let f = Held::<L> {
            inner: bench.fake(vec![Spec("a", "do a", None)]),
            recovered: std::cell::Cell::new(false),
            life: PhantomData,
        };
        let run = bench.path("run");
        let (_, code) = bench
            .drive_exit_from(&f, resume.then_some(run.as_path()), false)
            .await;
        assert_eq!(code, BUSY_EXIT, "{} {resume}", L::NAME);
    }
    let bench = Bench::new(HostKind::Codex);
    let (a, code) = bench
        .drive_exit_from(&bench.fake(vec![Spec("a", "do a", None)]), None, false)
        .await;
    assert!(a.finished && code == 0, "{code}: {}", a.text);
}

#[tokio::test]
async fn a_review_run_exits_busy() {
    the_run_command_exits_busy::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_triage_run_exits_busy() {
    the_run_command_exits_busy::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn an_audit_run_exits_busy() {
    the_run_command_exits_busy::<crate::run::audit::Audit>().await;
}
