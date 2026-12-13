//! The INCOMPLETE record of a stopped triage or audit names its run directory (`cliRun`), as a
//! stopped review's does, so retro prices it from that directory's task ledger rather than
//! counting it `missing` (realm @nick/craft, node #966).

use std::path::Path;

use serde_json::{Value, json};

use super::super::{Kind, filed_by};
use super::kinds::audit;
use super::{args, store_of, triage};

/// One process the host said spent 110 tokens, in `dir`'s task ledger.
fn ledgered(dir: &Path) {
    let line = json!({"type": "attempt", "id": "t", "label": "t", "backend": "opencode",
        "tier": "opus", "got": "answered", "costUsd": 0.5,
        "tokens": {"input": 30, "output": 20, "cacheRead": 40, "cacheWrite": 20, "total": 110}});
    std::fs::write(dir.join("tasks.jsonl"), format!("{line}\n")).unwrap();
}

fn filed(kind: Kind, dir: &Path, store: &Path) -> Value {
    let got = filed_by(kind, &args(Some(dir)), &store_of(store)).unwrap();
    assert_eq!(got["filed"], json!(true), "{got}");
    serde_json::from_str(&std::fs::read_to_string(got["file"].as_str().unwrap()).unwrap()).unwrap()
}

#[test]
fn a_stopped_triage_and_audit_name_their_run_directory_and_retro_prices_them_from_its_ledger() {
    for (kind, name) in [(Kind::Triage, "triage-findings"), (Kind::Audit, "audit")] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        match kind {
            Kind::Triage => triage(
                dir.path(),
                repo.path(),
                craft_triage::run::Phase::Validate,
                true,
            ),
            Kind::Audit | Kind::Review => {
                audit(dir.path(), repo.path(), craft_audit::state::Phase::Verify);
            }
        }
        let rec = filed(kind, dir.path(), store.path());
        assert_eq!(
            rec["cliRun"],
            json!(craft_store::monitor::path_name(dir.path())),
            "{name}: {rec}"
        );
        ledgered(dir.path());
        let mut skipped = craft_store::read::Skipped::default();
        let retro = crate::runs::retro_where(store.path(), &|_| true, &mut skipped).unwrap();
        let k = &retro.kinds[name];
        assert_eq!(
            (k.runs, k.priced, k.ledger, k.cost),
            (1, 1, 1, 110.0),
            "{name}: {k:?}"
        );
    }
}
