//! A run's own record that lands while `unfinished` waits for the store's lock — a write still in
//! flight in its own session when the driver gave up on the run: the store decides under the lock,
//! so no INCOMPLETE record is filed beside it.

use std::path::Path;
use std::time::Duration;

use serde_json::json;

use super::super::{Kind, filed_by};
use super::landed::{filed_already, kept};
use super::{args, rows, store_of, triage};

/// The run's record and its index row, as a write holding the lock lays them.
fn lay(store: &Path, identity: &str) {
    let name = "2026-12-01T10-00-00Z-workflow-triage-findings.json";
    let row = json!({"ts": "2026-12-01T10-00-00Z", "kind": "workflow",
        "name": "triage-findings", "filingId": identity});
    std::fs::write(store.join(name), row.to_string()).unwrap();
    std::fs::write(store.join("index.jsonl"), format!("{row}\n")).unwrap();
}

#[test]
fn a_record_that_lands_while_unfinished_waits_for_the_lock_has_none_beside_it() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (w, a) = (store_of(store.path()), args(Some(dir.path())));
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Plan,
        true,
    );
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    let (held, holding) = std::sync::mpsc::channel();
    let got = std::thread::scope(|sc| {
        let writer = sc.spawn(|| {
            craft_store::lock::with_index_lock(store.path(), || {
                held.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(400));
                lay(store.path(), "run-7");
                Ok(())
            })
            .unwrap();
        });
        holding.recv().unwrap();
        let got = filed_by(Kind::Triage, &a, &w).unwrap();
        writer.join().unwrap();
        got
    });
    filed_already(&got);
    assert_eq!(rows(store.path()).len(), 1, "{:?}", rows(store.path()));
}
