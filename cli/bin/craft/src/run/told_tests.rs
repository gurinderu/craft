//! A resume tells its run which command drives it now only under the run's lock: a resume another
//! process held the run from tells it nothing, and one that took the lock tells it before its step,
//! a refusal after that still read as one that took nothing (realm @nick/craft, node #947).

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use craft_review::filing::StoreWriter;

use super::{Busy, Told, Waiting, submitting_told};
use crate::unfinished::Kind;

/// Writes `told` into the run's state, counting each telling.
fn telling(count: &AtomicUsize) -> Told<'_> {
    Box::new(move |run: &Path| {
        count.fetch_add(1, Ordering::SeqCst);
        std::fs::write(run.join("state.json"), "{\"told\":true}").unwrap();
    })
}

#[test]
fn a_resume_another_process_holds_the_run_from_tells_it_nothing() {
    let run = tempfile::tempdir().unwrap();
    std::fs::write(run.path().join("state.json"), "{}").unwrap();
    let held = craft_step::claude::lock::hold(run.path()).unwrap();
    let _short = Waiting::at_most(Duration::from_millis(50));
    let count = AtomicUsize::new(0);
    let told = telling(&count);
    let w = StoreWriter::default();
    let busy = submitting_told(run.path(), (true, Some(&told)), (Kind::Triage, &w), || {
        anyhow::Ok(())
    })
    .unwrap_err();
    drop(held);
    assert!(busy.error.is::<Busy>(), "{:#}", busy.error);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(
        std::fs::read_to_string(run.path().join("state.json")).unwrap(),
        "{}",
        "the line the holder relies on"
    );
}

#[test]
fn a_resume_holding_the_lock_is_told_before_its_step_and_a_plain_submit_never() {
    let run = tempfile::tempdir().unwrap();
    std::fs::write(run.path().join("state.json"), "{}").unwrap();
    let count = AtomicUsize::new(0);
    let told = telling(&count);
    let w = StoreWriter::default();
    let plain = submitting_told(run.path(), (false, Some(&told)), (Kind::Triage, &w), || {
        anyhow::Ok(())
    });
    plain.unwrap();
    assert_eq!(
        count.load(Ordering::SeqCst),
        0,
        "a plain submit tells nothing"
    );
    let seen = submitting_told(run.path(), (true, Some(&told)), (Kind::Triage, &w), || {
        Ok(std::fs::read_to_string(run.path().join("state.json"))?)
    })
    .unwrap();
    assert_eq!(seen, "{\"told\":true}", "told before the step");
    // A resume refused by its step having taken nothing beyond the telling is still untaken.
    let refused = submitting_told(run.path(), (true, Some(&told)), (Kind::Triage, &w), || {
        anyhow::Result::<()>::Err(anyhow::anyhow!("refused"))
    })
    .unwrap_err();
    assert!(
        refused.error.is::<super::super::untaken::Untaken>(),
        "{:#}",
        refused.error
    );
    assert_eq!(count.load(Ordering::SeqCst), 2);
}
