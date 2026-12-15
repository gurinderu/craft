//! A run is listed once by the directory its records name, however they spelled it: a part filed
//! through a linked store and its record filed resolved are one run, and `x/lnk/../1-1` is the
//! directory the link leads to, never the `x/1-1` beside it (realm @nick/craft, node #984).

use std::path::Path;

use craft_store::filter::Filter;
use craft_store::read::Skipped;
use serde_json::json;

use super::from_records;

fn filed(store: &Path, name: &str, run: &Path) {
    let r = json!({"schemaVersion": 1, "ts": name, "name": "review", "kind": "workflow",
        "project": "p", "runtime": "opencode", "verdict": "Approve",
        "cliRun": run.display().to_string()});
    std::fs::write(
        store.join(format!("{name}-workflow-review.json")),
        r.to_string(),
    )
    .unwrap();
}

#[test]
fn one_run_spelled_through_a_link_is_listed_once_and_a_dot_dot_past_a_link_is_not_its_neighbour() {
    let d = tempfile::tempdir().unwrap();
    let (via, real, beside, alias) = crate::run::linked_run::lay(&d.path().join("dirs")).unwrap();
    let store = d.path().join("store");
    std::fs::create_dir_all(&store).unwrap();
    filed(&store, "2026-12-01T00-00-00Z", &alias.join("1-1"));
    filed(&store, "2026-12-02T00-00-00Z", &real);
    filed(&store, "2026-12-03T00-00-00Z", &beside);
    filed(&store, "2026-12-04T00-00-00Z", &via);
    let mut skipped = Skipped::default();
    let found: Vec<_> = from_records(&store, &Filter::default(), &mut skipped)
        .unwrap()
        .into_iter()
        .map(|s| (s.dir, s.record.unwrap()))
        .collect();
    assert_eq!(
        found,
        [
            (
                beside,
                "2026-12-03T00-00-00Z-workflow-review.json".to_owned()
            ),
            (real, "2026-12-04T00-00-00Z-workflow-review.json".to_owned()),
        ]
    );
}
