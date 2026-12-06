//! A recovery whose run's lock another process holds past the wait never runs: every kind's
//! `recover` fails busy — the busy line a step prints, exit 75 —, nothing read, filed or marked,
//! for its caller to try again as after a busy step; never `unknown`.

use std::path::Path;
use std::time::Duration;

use super::super::{AuditRecoverArgs, RecoverArgs, audit_ending, review_ending, triage_ending};
use super::review::{Unasked, args};
use crate::run::Waiting;

fn lost(run: &Path) -> RecoverArgs {
    RecoverArgs {
        run: run.to_path_buf(),
        harness: false,
        limit: Some("weekly".into()),
        output_tokens: None,
    }
}

#[test]
fn a_recovery_another_process_holds_the_run_from_is_busy_for_every_kind() {
    type Ending = fn(&Path) -> anyhow::Result<serde_json::Value>;
    let kinds: [(&str, Ending); 3] = [
        ("review", |run| {
            let mut a = args(false, Some("weekly"), false);
            a.lost.run = run.to_path_buf();
            review_ending(&a, &Unasked, None)
        }),
        ("triage", |run| triage_ending(&lost(run), &Unasked, None)),
        ("audit", |run| {
            audit_ending(
                &AuditRecoverArgs {
                    lost: lost(run),
                    craft_root: None,
                },
                &Unasked,
                None,
            )
        }),
    ];
    for (kind, ending) in kinds {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path();
        let other = craft_step::claude::lock::hold(run).unwrap();
        let _short = Waiting::at_most(Duration::from_millis(100));
        let e = ending(run).expect_err(kind);
        drop(other);
        let printed = crate::run::busy_printed(&e).unwrap_or_else(|| panic!("{kind}: {e:#}"));
        assert_eq!(
            printed["busy"]["run"],
            serde_json::json!(run.display().to_string()),
            "{kind}"
        );
        assert!(!craft_step::recovered::marked(run), "{kind}: not marked");
        assert!(!run.join("state.json").exists(), "{kind}");
    }
}
