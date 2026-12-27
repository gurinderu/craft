//! A resume naming a directory that does not exist is no lost step: there is no run to recover,
//! file or resume, and the answer says so — no status asked, no record, no telemetry lost.
use std::marker::PhantomData;

use super::*;
use crate::run::protocol::Lifecycle;

/// Every submit refused, as one on a directory with no run is.
struct Absent<L> {
    inner: Fake,
    recovered: std::cell::Cell<bool>,
    life: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Absent<L> {
    type Life = L;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submits.borrow_mut().push(said.clone());
        Err(anyhow::anyhow!("{} holds no run (no state.json)", run.display()).into())
    }
    fn recover(&self, _: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        self.recovered.set(true);
        bail!("no run is recovered")
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

/// What stands at the resumed path.
#[derive(Debug, Clone, Copy)]
enum At {
    /// Nothing.
    Nothing,
    /// A file.
    File,
    /// A run directory whose parent cannot be searched.
    Unsearchable,
}

async fn a_resume_of_no_run_is_answered_no_such_run<L: Lifecycle>() {
    for at in [At::Nothing, At::File, At::Unsearchable] {
        a_resume_of_no_run_directory::<L>(at).await;
    }
}

/// An unsearchable directory, searchable again when dropped — even when its test fails, so the
/// temporary directory holding it can be removed.
struct Shut(PathBuf);

impl Drop for Shut {
    fn drop(&mut self) {
        searchable(&self.0, true);
    }
}

/// The path a resume names, as `at` lays it under `bench`; the unsearchable parent, shut.
fn laid(bench: &Bench, at: At) -> (PathBuf, Option<Shut>) {
    match at {
        At::Nothing => (bench.path("absent"), None),
        At::File => {
            let file = bench.path("absent");
            std::fs::write(&file, "not a run").unwrap();
            (file, None)
        }
        At::Unsearchable => {
            let parent = bench.path("shut");
            let run = parent.join("run");
            std::fs::create_dir_all(&run).unwrap();
            searchable(&parent, false);
            (run, Some(Shut(parent)))
        }
    }
}

/// `dir` made searchable, or not.
#[cfg(unix)]
fn searchable(dir: &Path, yes: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if yes { 0o755 } else { 0o000 };
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(not(unix))]
fn searchable(_: &Path, _: bool) {
    unreachable!("an unsearchable parent is laid on Unix only")
}

/// Whether an unsearchable parent can be laid here: on Unix, for a user other than root, who
/// searches any directory.
fn can_shut() -> bool {
    #[cfg(unix)]
    return !nix::unistd::geteuid().is_root();
    #[cfg(not(unix))]
    return false;
}

async fn a_resume_of_no_run_directory<L: Lifecycle>(at: At) {
    if matches!(at, At::Unsearchable) && !can_shut() {
        #[expect(
            clippy::print_stderr,
            reason = "a case skipped says so where the test runs"
        )]
        {
            eprintln!("skipped: no unsearchable parent can be laid here (not Unix, or root)");
        }
        return;
    }
    let bench = Bench::new(HostKind::Codex);
    let f = Absent::<L> {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        recovered: std::cell::Cell::new(false),
        life: PhantomData,
    };
    let (absent, _shut) = laid(&bench, at);
    let a = bench.drive_from(&f, Some(&absent)).await;
    let name = L::NAME;
    assert!(!a.finished, "{name}: {}", a.text);
    let said = format!(
        "{name} could not resume: there is no run directory at {} (",
        absent.display()
    );
    assert!(a.text.contains(&said), "{name} {at:?}: {said}: {}", a.text);
    for unsaid in [
        "Telemetry",
        "completion could not be established",
        "--run '",
    ] {
        assert!(!a.text.contains(unsaid), "{name}: {unsaid}: {}", a.text);
    }
    assert!(!f.recovered.get(), "{name}: no recovery is asked");
    assert!(
        f.inner.filed.borrow().is_empty(),
        "{name}: nothing filed: {:?}",
        f.inner.filed.borrow()
    );
    assert_eq!(a.run, None, "{name}: no run named");
    if name != "review" {
        assert!(
            a.text.contains(crate::run::stepped::NO_RUN),
            "{name}: {}",
            a.text
        );
    }
}

#[tokio::test]
async fn a_review_resume_of_no_run_is_answered_no_such_run() {
    a_resume_of_no_run_is_answered_no_such_run::<crate::run::protocol::Review>().await;
}

#[tokio::test]
async fn a_triage_resume_of_no_run_is_answered_no_such_run() {
    a_resume_of_no_run_is_answered_no_such_run::<crate::run::triage::Triage>().await;
}

#[tokio::test]
async fn an_audit_resume_of_no_run_is_answered_no_such_run() {
    a_resume_of_no_run_is_answered_no_such_run::<crate::run::audit::Audit>().await;
}
