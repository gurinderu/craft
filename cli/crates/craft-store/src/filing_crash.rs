//! A writer killed after each of its filing steps, then a retry replayed twice: one record, one
//! index row, each retry answered `already filed` (realm @nick/craft, #555, #556, #559). The child
//! is this test binary run again on [`child_files_until_killed`], killed by [`super::crash_after`].
use crate::finalize::{Asked, Said, finalize};
use crate::git::GitId;
use crate::js::{Js, Obj};
use crate::write::Writing;
use std::path::Path;
use std::process::Command;

/// The step the child dies after.
pub(super) const AFTER: &str = "CRAFT_STORE_CRASH_AFTER";
/// The store the child files into; absent, the child test does nothing.
const STORE: &str = "CRAFT_STORE_CRASH_STORE";
/// The identity the child's record files under; absent, it carries none.
const ID: &str = "CRAFT_STORE_CRASH_ID";

const STEPS: [&str; 7] = [
    "intent",
    "marker",
    "verified",
    "detail",
    "index",
    "proof",
    "intent-unlink",
];

pub(super) fn raw() -> Obj {
    Obj::new()
        .with("kind", Js::str("workflow"))
        .with("name", Js::str("review"))
        .with("verdict", Js::str("Approve"))
}

pub(super) fn writing(store: &Path) -> Writing {
    Writing {
        store: store.into(),
        project: "/p".into(),
        workdir: store.into(),
        session: String::new(),
        git_id: GitId::default(),
        observe: false,
        craft_commit: None,
        now: 0,
    }
}

fn filed(store: &Path, retry: bool) -> Result<Said, crate::StoreError> {
    filed_as(&raw(), store, retry)
}

fn filed_as(raw: &Obj, store: &Path, retry: bool) -> Result<Said, crate::StoreError> {
    let dir = store.join(".partial/run");
    let mut said = Said::default();
    finalize(
        raw,
        &writing(store),
        Asked {
            dir: dir.to_str().unwrap(),
            retry,
            ..Asked::default()
        },
        &mut said,
    )?;
    Ok(said)
}

#[test]
fn child_files_until_killed() {
    let Ok(store) = std::env::var(STORE) else {
        return;
    };
    let raw = match std::env::var(ID) {
        Ok(id) => raw().with(crate::identity::FIELD, Js::str(&id)),
        Err(_) => raw(),
    };
    drop(filed_as(&raw, Path::new(&store), false));
}

pub(super) fn details(store: &Path) -> usize {
    std::fs::read_dir(store)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".json")
        })
        .count()
}

fn under(dir: &Path, what: impl Fn(&str) -> bool) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| {
        d.filter(|e| what(&e.as_ref().unwrap().file_name().to_string_lossy()))
            .count()
    })
}

/// What a writer killed after `step` left: each step's leftover, and none of a later one's.
fn left(step: &str, store: &Path) {
    let at = STEPS.iter().position(|s| *s == step).unwrap();
    let after = |s: &str| at >= STEPS.iter().position(|x| *x == s).unwrap();
    assert_eq!(
        under(&store.join(super::INTENTS), |n| n.ends_with(".json")),
        1,
        "{step}"
    );
    let marked = store
        .join(".partial/run")
        .join(crate::checkpoint::FINALIZED_MARKER);
    assert_eq!(marked.exists(), after("marker"), "{step}: the marker");
    let staged = std::fs::read_dir(store)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".filing-stage-")
        })
        .any(|p| under(&p, |n| n.ends_with(".json")) == 1);
    assert_eq!(
        staged,
        step == "verified",
        "{step}: a detail staged, not linked"
    );
    assert_eq!(
        details(store),
        usize::from(after("detail")),
        "{step}: the detail"
    );
    assert_eq!(
        store.join("index.jsonl").exists(),
        after("index"),
        "{step}: the index"
    );
    let proofs = under(&store.join(".finalize-proofs"), |_| true);
    assert_eq!(proofs > 0, after("proof"), "{step}: the proof");
}

fn killed_after(step: &str, store: &Path) {
    killed_as(step, store, None);
}

pub(super) fn killed_as(step: &str, store: &Path, id: Option<&str>) {
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args([
            "write::filing::crash::child_files_until_killed",
            "--exact",
            "--test-threads=1",
        ])
        .env(AFTER, step)
        .env(STORE, store);
    if let Some(id) = id {
        child.env(ID, id);
    }
    let out = child.output().unwrap();
    assert!(!out.status.success(), "{step}: the child was not killed");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(out.status.signal(), Some(9), "{step}: {out:?}");
    }
    left(step, store);
    // The dead child's lock, aged past stale as its owner never comes back to it.
    if let Ok(lock) = std::fs::File::options()
        .write(true)
        .open(store.join(crate::lock::LOCK))
    {
        let then = std::time::SystemTime::now() - 2 * crate::lock::STALE;
        lock.set_modified(then).unwrap();
    }
}

/// The one detail and the index a store holds, its own path written `<store>`.
fn landed(store: &Path) -> (String, String) {
    let detail = std::fs::read_dir(store)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "json"))
        .unwrap();
    let own = |t: String| t.replace(&store.display().to_string(), "<store>");
    let name = detail.file_name().unwrap().to_string_lossy().into_owned();
    let index = std::fs::read_to_string(store.join("index.jsonl")).unwrap();
    (
        format!("{name}\n{}", own(std::fs::read_to_string(&detail).unwrap())),
        own(index),
    )
}

#[test]
fn a_writer_killed_after_each_filing_step_is_replayed_to_one_record_twice() {
    let whole = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(whole.path().join(".partial/run")).unwrap();
    filed(whole.path(), false).unwrap();
    let uninterrupted = landed(whole.path());
    for step in STEPS {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
        killed_after(step, d.path());
        for _ in 0..2 {
            let said = filed(d.path(), true).unwrap();
            assert!(
                said.out.iter().any(|s| s.starts_with("already filed")),
                "{step}: {said:?}"
            );
        }
        assert_eq!(details(d.path()), 1, "{step}");
        let intents = std::fs::read_dir(d.path().join(".filing-intents")).unwrap();
        assert_eq!(intents.count(), 0, "{step}: the replayed intent is cleared");
        let index = std::fs::read_to_string(d.path().join("index.jsonl")).unwrap();
        assert_eq!(index.lines().count(), 1, "{step}: {index}");
        assert_eq!(
            landed(d.path()),
            uninterrupted,
            "{step}: the replayed record and its row are the uninterrupted filing's"
        );
    }
}

#[test]
fn a_write_bound_not_to_stand_beside_a_killed_writers_record_files_nothing() {
    for step in ["intent", "detail"] {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
        killed_as(step, d.path(), Some("run-1#1"));
        let stop = raw()
            .with("verdict", Js::str("INCOMPLETE"))
            .with(crate::identity::FIELD, Js::str("run-1#1#unfinished-1"));
        let beside = |unless: &str| {
            let mut said = Said::default();
            let asked = Asked {
                unless: Some(unless),
                ..Asked::default()
            };
            finalize(&stop, &writing(d.path()), asked, &mut said).unwrap();
            said
        };
        let said = beside("run-1#1");
        assert!(said.held, "{step}: {said:?}");
        assert!(
            said.out[0].starts_with("already filed "),
            "{step}: {said:?}"
        );
        assert_eq!(
            details(d.path()),
            1,
            "{step}: the original replayed, nothing beside it"
        );
        let index = std::fs::read_to_string(d.path().join("index.jsonl")).unwrap();
        assert!(index.contains(r#""filingId":"run-1#1""#), "{step}: {index}");
        let said = beside("run-1#2");
        assert!(
            !said.held,
            "{step}: another run's record holds nothing back"
        );
        assert_eq!(details(d.path()), 2, "{step}");
    }
}
