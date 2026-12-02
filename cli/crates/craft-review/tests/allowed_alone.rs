//! What the reviewer's allowed list names beside the profiles' lenses when it names none of a part's
//! (realm @nick/craft, node #844): a lens the list names never silently disappears. The
//! repository's own reviewers it names run over the whole change though no part has a lens of its
//! own; the contract lens it names, which runs beside a part's lenses, is said not run, with why.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::allowed::start;
use common::workspace::workspace;
use common::{fixture, ids, lens, submit};
use craft_review::step::StartOptions;
use serde_json::{Map, Value, json};

/// The run to its end, every task answered with nothing: the finished step and every id handed out.
fn to_the_end(run: &Path, mut s: Value) -> (Value, Vec<String>) {
    let mut seen = Vec::new();
    while s.get("done") == Some(&json!(false)) {
        seen.extend(ids(&s));
        let all: Map<String, Value> = ids(&s).into_iter().map(|id| (id, lens("x", &[]))).collect();
        s = submit(run, Value::Object(all));
    }
    (s, seen)
}

fn report(s: &Value) -> String {
    std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap()
}

#[test]
fn a_reviewer_the_list_names_runs_though_no_part_has_a_lens() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, s) = start(repo.path(), out.path(), Some(&["extra:reviewer"]), |o| {
        StartOptions {
            extra_lenses: Some("reviewer".into()),
            ..o
        }
    });
    assert_eq!(ids(&s), ["extra-0-reviewer"], "{s}");
    let (done, _) = to_the_end(&run, s);
    let report = report(&done);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    assert!(
        report.contains("Ran: reviewer.")
            && report.contains("rust part the reviewer's allowed list left with no lens"),
        "{report}"
    );
}

/// A run over the workspace under `listed`, in unit mode when `units`, to its end: its report, and
/// whether any contract lens was handed out.
fn workspace_run(listed: &[&str], units: bool) -> (String, bool) {
    let (repo, out) = (workspace(7, 120), tempfile::tempdir().unwrap());
    let (run, s) = start(repo.path(), out.path(), Some(listed), |o| StartOptions {
        unit_scope: units,
        ..o
    });
    let (done, seen) = to_the_end(&run, s);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let contract = seen.iter().any(|id| id.contains("-contract-"));
    (report(&done), contract)
}

const CONTRACT_GAP: &str = "rust contract lens the reviewer's allowed list names";

#[test]
fn a_contract_lens_the_list_names_on_a_part_with_no_lens_is_said_not_run() {
    let (report, contract) = workspace_run(&["rust:contract"], true);
    assert!(!contract);
    assert!(
        report.contains(&format!(
            "{CONTRACT_GAP} — not run: no ordinary lens runs on this part"
        )),
        "{report}"
    );
    let (unnamed, _) = workspace_run(&["general:correctness"], true);
    assert!(!unnamed.contains(CONTRACT_GAP), "not named: {unnamed}");
    let (no_units, _) = workspace_run(&["rust:contract"], false);
    assert!(!no_units.contains(CONTRACT_GAP), "no unit mode: {no_units}");
}
