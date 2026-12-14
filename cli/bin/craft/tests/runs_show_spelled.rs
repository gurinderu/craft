//! `craft runs show` prints a record as stored, but what JSON leaves raw — DEL, the C1 controls,
//! an invisible format character a reviewed repository put in its path or branch — spelled, so no
//! terminal obeys it, and the text still reads back as the record (realm @nick/craft, node #884).
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::process::Command;

use serde_json::{Value, json};

const PROJECT: &str = "/w/a\u{7f}b\u{9b}2Jc\u{202e}d";
const SPELLED: &str = r"/w/a\u007fb\u009b2Jc\u202ed";

fn show(store: &std::path::Path, json: bool) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_craft"));
    c.args(["runs", "show", "2026-11-01"])
        .arg("--store")
        .arg(store);
    if json {
        c.arg("--json");
    }
    let out = c.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_shown_record_spells_what_json_leaves_raw_and_reads_back_the_same() {
    let d = tempfile::tempdir().unwrap();
    let record = json!({"schemaVersion": 1, "kind": "workflow", "name": "review",
        "ts": "2026-11-01T10-00-00Z", "craftVersion": "1.0.0", "project": PROJECT,
        "branch": "feat\u{85}x", "verdict": "Approve"});
    std::fs::write(
        d.path().join("2026-11-01T10-00-00Z-workflow-review.json"),
        record.to_string(),
    )
    .unwrap();
    for json in [true, false] {
        let text = show(d.path(), json);
        assert!(text.contains(SPELLED), "{json}: {text}");
        assert!(text.contains(r"feat\u0085x"), "{json}: {text}");
        assert!(
            !text
                .chars()
                .any(|c| (c.is_control() && c != '\n') || c == '\u{202e}'),
            "{json}: {text:?}"
        );
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, record, "{json}");
    }
}
