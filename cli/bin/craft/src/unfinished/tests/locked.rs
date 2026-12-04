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
