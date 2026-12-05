use super::{ids, rec};
use crate::memory::RecordKind;
use crate::memory::slot::Slot;

#[test]
fn the_closest_go_first_whole_repository_rules_last_and_newer_first_within_each() {
    let slot = Slot {
        records: vec![
            rec(
                "rule-repo",
                RecordKind::Rule,
                ".",
                "2026-09-01",
                &["src/m/a.rs"],
            ),
            rec(
                "broad-old",
                RecordKind::Decision,
                "src",
                "2026-01-01",
                &["src/m/a.rs"],
            ),
            rec(
                "dir",
                RecordKind::Question,
                "src/m",
                "2026-02-01",
                &["src/m/a.rs"],
            ),
            rec(
                "file-old",
                RecordKind::Decision,
                "src/m/a.rs",
                "2026-01-01",
                &["src/m/a.rs"],
            ),
            rec(
                "broad-new",
                RecordKind::Decision,
                "src",
                "2026-03-01",
                &["src/m/a.rs"],
            ),
            rec(
                "file-new",
                RecordKind::Decision,
                "src/m/a.rs",
                "2026-05-01",
                &["src/m/a.rs"],
            ),
            rec(
                "decision-repo",
                RecordKind::Decision,
                ".",
                "2026-08-01",
                &["src/m/a.rs"],
            ),
        ],
    };
    assert_eq!(
        ids(&slot, "", "errors"),
        [
            "file-new",
            "file-old",
            "dir",
            "broad-new",
            "broad-old",
            "decision-repo",
            "rule-repo"
        ]
    );
}
