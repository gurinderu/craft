//! The native audit's steps that save its run: a submit waits for the run's lock, and a plain one
//! on a run a recovery marked stopped is refused, filing that stop again as an audit's.

use std::path::PathBuf;

use super::{InProcess, Said};
use crate::run::protocol::Protocol;

#[test]
fn a_native_audit_submit_waits_for_the_run_s_lock() {
    crate::run::locked_tests::waits_for_the_lock(|run| {
        let proto = InProcess {
            start: None,
            told: None,
            run_dir_given: false,
            craft_root: PathBuf::new(),
        };
        proto.submit(run, &Said::default()).is_ok()
    });
}

#[test]
fn a_native_audit_submit_refuses_a_run_a_recovery_marked_stopped() {
    let proto = InProcess {
        start: None,
        told: None,
        run_dir_given: false,
        craft_root: PathBuf::new(),
    };
    crate::run::marked_tests::refuses_a_marked_run(
        crate::run::marked_tests::audit,
        |run, said| proto.submit(run, said).map_err(|f| f.error),
        true,
    );
}

#[test]
fn a_native_audit_files_a_refused_run_s_stop_as_an_audit() {
    let proto = InProcess {
        start: None,
        told: None,
        run_dir_given: false,
        craft_root: PathBuf::new(),
    };
    crate::run::marked_tests::refiles_as_its_kind(
        crate::run::marked_tests::audit,
        |run, said| proto.submit(run, said).map_err(|f| f.error),
        "the run was started without --record: it files no record",
    );
}
