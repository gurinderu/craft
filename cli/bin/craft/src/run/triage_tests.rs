//! The native triage's steps that save its run: a submit waits for the run's lock, and a plain one
//! on a run a recovery marked stopped is refused, filing that stop again as a triage's.

use super::{InProcess, Said};
use crate::run::protocol::Protocol;

#[test]
fn a_native_triage_submit_waits_for_the_run_s_lock() {
    crate::run::locked_tests::waits_for_the_lock(|run| {
        InProcess {
            start: None,
            told: None,
        }
        .submit(run, &Said::default())
        .is_ok()
    });
}

#[test]
fn a_native_triage_submit_refuses_a_run_a_recovery_marked_stopped() {
    crate::run::marked_tests::refuses_a_marked_run(
        crate::run::marked_tests::triage,
        |run, said| {
            InProcess {
                start: None,
                told: None,
            }
            .submit(run, said)
            .map_err(|f| f.error)
        },
        true,
    );
}

#[test]
fn a_native_triage_files_a_refused_run_s_stop_as_a_triage() {
    crate::run::marked_tests::refiles_as_its_kind(
        crate::run::marked_tests::triage,
        |run, said| {
            InProcess {
                start: None,
                told: None,
            }
            .submit(run, said)
            .map_err(|f| f.error)
        },
        "the run was started without --record: it files no record",
    );
}
