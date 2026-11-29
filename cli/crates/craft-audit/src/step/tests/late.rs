//! A pass that died after its record landed in the store and before it kept that filing, resumed
//! more than an hour later: one record of the pass in the store, whether its checkout is still
//! there or not (realm @nick/craft, node #757).

use std::path::Path;
use std::time::{Duration, SystemTime};

use craft_review::filing::StoreWriter;
use serde_json::Value;

use super::{RESUME, Scratch, args, clean, next, open, scratch};
use crate::step::Said;
use crate::step::filing::{Filed, keep};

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

/// The first pass run to its end with the real store, then left as a death between the store's
/// write and the kept filing leaves it; the file it filed.
fn died_after_the_write(s: &Scratch, w: &StoreWriter, store: &Path) -> String {
    let step = open(s, args(None), w);
    clean(&s.run, &step);
    let done = next(&s.run, w, &Said::default());
    assert_eq!(done["filing"]["record"], "filed", "{done}");
    let attempted = Filed {
        pass: 1,
        record: "attempted".into(),
        ..Filed::default()
    };
    keep(&s.run, &attempted).unwrap();
    age_proofs(store);
    done["filing"]["file"].as_str().unwrap().to_owned()
}

fn refiled(s: &Scratch, w: &StoreWriter) -> Value {
    next(&s.run, w, &RESUME)
}

#[test]
fn a_late_retry_of_a_pass_cut_before_its_outcome_files_no_second_record() {
    let (s, store) = (scratch(&["tool.py"]), tempfile::tempdir().unwrap());
    let w = StoreWriter {
        store: Some(store.path().to_path_buf()),
    };
    let first = died_after_the_write(&s, &w, store.path());
    let kept = crate::state::load(&s.run).unwrap().args.record.unwrap().id;
    let landed = std::fs::read_to_string(&first).unwrap();
    assert!(
        landed.contains(&format!(r#""filingId": "{kept}#1""#)),
        "the pass files under the run's identity: {landed}"
    );
    let again = refiled(&s, &w);
    assert_eq!(again["filing"]["record"], "filed", "{again}");
    assert_eq!(again["filing"]["file"], first.as_str(), "{again}");
    assert_eq!(index_rows(store.path()), 1);
}

#[test]
fn a_late_retry_of_a_pass_after_the_checkout_is_gone_files_no_second_record() {
    let (s, store) = (scratch(&["tool.py"]), tempfile::tempdir().unwrap());
    let w = StoreWriter {
        store: Some(store.path().to_path_buf()),
    };
    let first = died_after_the_write(&s, &w, store.path());
    std::fs::remove_dir_all(&s.repo).unwrap();
    let again = refiled(&s, &w);
    assert_eq!(again["filing"]["record"], "filed", "{again}");
    assert_eq!(again["filing"]["file"], first.as_str(), "{again}");
    assert_eq!(index_rows(store.path()), 1);
}
