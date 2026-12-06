//! `craft <kind> unfinished` files a run's record, which saves in the run's state, under the run's
//! lock: a recovery run by hand on the run, which marks its stop in that state, and this filing
//! wait for each other (realm @nick/craft, node #841).

use super::super::{Kind, filed_by};
use super::{args, store_of};

#[test]
fn an_unfinished_filing_of_each_kind_waits_for_the_run_s_lock() {
    for kind in [Kind::Review, Kind::Triage, Kind::Audit] {
        crate::run::locked_tests::waits_for_the_lock(move |run| {
            let store = tempfile::tempdir().unwrap();
            filed_by(kind, &args(Some(run)), &store_of(store.path())).is_ok()
        });
    }
}

/// A filing another process holds the run from past the wait files nothing and fails as busy: the
/// binary prints its busy line (`crate::run::busy_printed`), which the driver reads as busy, never
/// as a record lost.
#[test]
fn an_unfinished_filing_another_holds_the_run_from_is_busy_and_files_nothing() {
    for kind in [Kind::Review, Kind::Triage, Kind::Audit] {
        let (run, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let other = craft_step::claude::lock::hold(run.path()).unwrap();
        let _short = crate::run::Waiting::at_most(std::time::Duration::from_millis(100));
        let e = filed_by(kind, &args(Some(run.path())), &store_of(store.path())).unwrap_err();
        let busy = crate::run::busy_printed(&e).unwrap_or_else(|| panic!("{kind:?}: {e:#}"));
        let dir = run.path().display().to_string();
        assert_eq!(
            busy,
            serde_json::json!({"busy": {"run": dir, "why": format!(
                "taking the run's lock in {dir}: writing {dir}/host-observed.lock: another step held it for over 1s"
            )}}),
            "{kind:?}"
        );
        // What the binary prints of it, and its exit.
        let mut out = Vec::new();
        assert_eq!(
            crate::report_to(Err(e), &mut out),
            std::process::ExitCode::from(crate::run::BUSY_EXIT),
            "{kind:?}"
        );
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{busy}\n"),
            "{kind:?}: the busy line alone"
        );
        assert!(
            super::rows(store.path()).is_empty(),
            "{kind:?}: nothing filed"
        );
        drop(other);
    }
}
