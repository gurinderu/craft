//! A stop whose recovery's own filing did not land is filed again by the refused submit, once and
//! for the cause the recovery's mark names: a review's failed record is sent again as a retry.

use craft_review::filing::{StopCause, UNFINISHED, Writer};
use serde_json::{Value, json};

use super::super::{FILED_ALREADY, NOT_LANDED};
use super::{KINDS, landed, marked, not_run, recovered, refile};
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of};

/// A writer whose store is down.
struct Down;

impl Writer for Down {
    fn write(
        &self,
        _: &craft_review::filing::Call<'_>,
    ) -> Result<Value, craft_review::filing::WriteError> {
        Err(craft_review::filing::WriteError::Broken(
            "the store is down".into(),
        ))
    }
}

#[test]
fn a_stop_whose_recovery_filing_failed_is_filed_again_once_for_its_cause() {
    for kind in KINDS {
        for cause in [StopCause::Limit, StopCause::Harness, StopCause::Step] {
            let (dir, repo, store) = (
                tempfile::tempdir().unwrap(),
                tempfile::tempdir().unwrap(),
                tempfile::tempdir().unwrap(),
            );
            let w = store_of(store.path());
            marked(kind, (dir.path(), repo.path()), &w, cause);
            let failed = recovered(kind, dir.path(), &Down, cause);
            assert_eq!(failed["filed"], json!(false), "{kind:?}: {failed}");
            let down = refile(kind, dir.path(), &Down);
            assert_eq!(down.line, NOT_LANDED, "{kind:?}: {down:?}");
            assert!(down.lost[0].contains("the store is down"), "{down:?}");
            assert!(rows(store.path()).is_empty(), "{kind:?}");
            let first = refile(kind, dir.path(), &w);
            assert_eq!(first.line, landed(kind), "{kind:?} {cause:?}: {first:?}");
            assert_eq!(not_run(store.path()), [json!([UNFINISHED, cause.note()])]);
            refile(kind, dir.path(), &w);
            assert_eq!(rows(store.path()).len(), 1, "{kind:?}: filed once");
        }
    }
}

/// A recovery that marked the run and died before its filing, then a second recovery that marks it
/// for another cause and whose filing fails: the refused submit files the second one's cause.
#[test]
fn a_stop_marked_again_by_a_later_recovery_is_filed_for_that_recovery_s_cause() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        marked(kind, (dir.path(), repo.path()), &w, StopCause::Limit);
        let later = StopCause::Harness;
        craft_step::recovered::mark(dir.path(), crate::unfinished::cause::key(later)).unwrap();
        let failed = recovered(kind, dir.path(), &Down, later);
        assert_eq!(failed["filed"], json!(false), "{kind:?}: {failed}");
        let refiled = refile(kind, dir.path(), &w);
        assert_eq!(refiled.line, landed(kind), "{kind:?}: {refiled:?}");
        assert_eq!(
            not_run(store.path()),
            [json!([UNFINISHED, later.note()])],
            "{kind:?}: the cause of the recovery that filed last"
        );
    }
}

/// Writes into a real store, and loses each record's answer once it landed.
struct Lossy(craft_review::filing::StoreWriter);

impl Writer for Lossy {
    fn write(
        &self,
        call: &craft_review::filing::Call<'_>,
    ) -> Result<Value, craft_review::filing::WriteError> {
        let answer = self.0.write(call)?;
        if call.command == "finalize" {
            return Err(craft_review::filing::WriteError::Broken(
                "the answer was lost".into(),
            ));
        }
        Ok(answer)
    }
}

/// A review's stop whose recovery's record landed, its answer lost, is said filed already by the
/// refused submit, however late, and not filed twice.
#[test]
fn a_review_s_stop_that_landed_unanswered_is_said_filed_already_however_late() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = store_of(store.path());
    marked(
        Kind::Review,
        (dir.path(), repo.path()),
        &w,
        StopCause::Limit,
    );
    let lossy = Lossy(store_of(store.path()));
    let failed = recovered(Kind::Review, dir.path(), &lossy, StopCause::Limit);
    assert_eq!(failed["filed"], json!(false), "{failed}");
    assert_eq!(rows(store.path()).len(), 1, "it landed");
    // Every proof gone, as an hour's age leaves them.
    std::fs::remove_dir_all(store.path().join(".finalize-proofs")).unwrap();
    let again = refile(Kind::Review, dir.path(), &w);
    assert_eq!(rows(store.path()).len(), 1, "no second record");
    assert_eq!(again.line, FILED_ALREADY, "{again:?}");
    assert!(again.lost.is_empty(), "{again:?}");
}
