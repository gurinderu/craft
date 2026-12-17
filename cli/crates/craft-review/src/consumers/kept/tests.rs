//! Where the graph's program is found, a key's lock, and how long an answer is kept.

use std::time::{Duration, SystemTime};

use super::key::located;
use super::lock::locked;
use super::prune;
use crate::cancel::Cancel;

#[test]
fn a_bare_name_is_found_on_the_path_and_a_path_is_taken_as_it_is() {
    let t = tempfile::tempdir().unwrap();
    let named = format!("cbm{}", std::env::consts::EXE_SUFFIX);
    std::fs::write(t.path().join(&named), "").unwrap();
    let path = Some(t.path().as_os_str().to_owned());
    assert_eq!(located("cbm", path), Some(t.path().join(&named)));
    assert_eq!(located("cbm", Some("".into())), None);
    let at = t.path().join("elsewhere").join("cbm");
    let named = at.display().to_string();
    assert_eq!(located(&named, None), Some(at));
}

#[test]
fn a_keep_removes_the_answers_kept_longer_than_thirty_days_and_no_younger_one() {
    let t = tempfile::tempdir().unwrap();
    let aged = |name: &str, hours: u64| {
        let p = t.path().join(name);
        let f = std::fs::File::create(&p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_hours(hours))
            .unwrap();
        p
    };
    let old = aged("old.json", 30 * 24 + 1);
    let young = aged("young.json", 30 * 24 - 1);
    prune(t.path());
    assert!(!old.exists() && young.exists());
}

#[test]
fn a_key_s_lock_is_had_by_one_run_at_a_time_and_waited_for_no_longer_than_asked() {
    let t = tempfile::tempdir().unwrap();
    let wait = Duration::from_millis(300);
    let none = Cancel::default();
    let first = locked(t.path(), "k", wait, &none).unwrap();
    let start = std::time::Instant::now();
    assert!(locked(t.path(), "k", wait, &none).is_none());
    assert!(start.elapsed() >= wait, "it did not wait");
    assert!(
        locked(t.path(), "other", wait, &none).is_some(),
        "another key's"
    );
    let stopped = Cancel::default();
    stopped.cancel();
    let start = std::time::Instant::now();
    assert!(locked(t.path(), "k", Duration::from_secs(30), &stopped).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "a stop was waited through"
    );
    drop(first);
    assert!(
        locked(t.path(), "k", wait, &none).is_some(),
        "a lock let go stays had"
    );
}
