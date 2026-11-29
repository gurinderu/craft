//! A run that died after its record landed in the store and before it kept that filing, resumed
//! more than an hour later: one record in the store, whether its checkout is still there or not
//! (realm @nick/craft, node #684).

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::recording::{CASE, recording};
use super::{case, git_repo, run_in};
use crate::step::filing::{Filed, keep};
use crate::step::{Said, submit};

/// Every proof the store left aged past the hour a retry's proof lives.
fn age_proofs(store: &Path) {
    let then = SystemTime::now() - Duration::from_secs(2 * 3600);
    for e in std::fs::read_dir(store.join(".finalize-proofs")).unwrap() {
        let f = std::fs::File::options()
            .write(true)
            .open(e.unwrap().path())
            .unwrap();
        f.set_modified(then).unwrap();
    }
}

fn index_rows(store: &Path) -> usize {
    std::fs::read_to_string(store.join("index.jsonl"))
        .unwrap()
        .lines()
        .count()
}

/// Runs the case to its end over `repo` with the real store, then leaves the run as a death
/// between the store's write and the kept filing leaves it.
fn died_after_the_write(repo: &Path, store: &Path) -> (tempfile::TempDir, String) {
    let w = craft_review::filing::StoreWriter {
        store: Some(store.to_path_buf()),
    };
    let (dir, step) = run_in(&case(CASE), repo, &[], Some(recording()), &w);
    assert_eq!(step["filing"]["record"], "filed", "{step}");
    let file = step["filing"]["file"].as_str().unwrap().to_owned();
    let attempted = Filed {
        record: "attempted".into(),
        ..Filed::default()
    };
    keep(dir.path(), &attempted).unwrap();
    age_proofs(store);
    (dir, file)
}

fn resumed(dir: &Path, store: &Path) -> Value {
    let w = craft_review::filing::StoreWriter {
        store: Some(store.to_path_buf()),
    };
    let said = Said {
        resume: true,
        ..Said::default()
    };
    submit(dir, None, &said, &w).unwrap()
}

#[test]
fn a_late_retry_of_a_filing_cut_before_its_outcome_files_no_second_record() {
    let (repo, store) = (git_repo(), tempfile::tempdir().unwrap());
    let (dir, first) = died_after_the_write(repo.path(), store.path());
    let again = resumed(dir.path(), store.path());
    assert_eq!(again["filing"]["record"], "filed", "{again}");
    assert_eq!(again["filing"]["file"], first.as_str(), "{again}");
    assert_eq!(index_rows(store.path()), 1);
}

#[test]
fn a_late_retry_after_the_checkout_is_gone_files_no_second_record() {
    let (repo, store) = (git_repo(), tempfile::tempdir().unwrap());
    let (dir, first) = died_after_the_write(repo.path(), store.path());
    drop(repo);
    let again = resumed(dir.path(), store.path());
    assert_eq!(again["filing"]["record"], "filed", "{again}");
    assert_eq!(again["filing"]["file"], first.as_str(), "{again}");
    assert_eq!(index_rows(store.path()), 1);
}
