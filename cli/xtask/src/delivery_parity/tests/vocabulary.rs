//! The tables are not remembered: each word is run through the JavaScript that reads it at run time. The `ok` row is
//! pinned by recognition, since `parseVerdict` falls through to `Approve` for any word; the other rows by the token
//! `parseVerdict` returns. Only the table → engine direction, and only OpenCode's engine (node #57's ceiling).

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::super::tables::{EVIDENCE, OUTCOMES};

/// Imports the module named by the first argument and prints what the expression in the second makes of it, as JSON.
const SHIM: &str = r"
import { pathToFileURL } from 'node:url'
const m = await import(pathToFileURL(process.argv[1]).href)
const words = JSON.parse(process.argv[3])
process.stdout.write(JSON.stringify(new Function('m', 'words', process.argv[2])(m, words)))
";

fn node(module: &str, expr: &str, words: &Value) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ran = Command::new("node")
        .args(["--input-type=module", "-e", SHIM])
        .arg(root.join(module))
        .arg(expr)
        .arg(words.to_string())
        .output()
        .expect("node runs");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    serde_json::from_slice(&ran.stdout).unwrap()
}

fn words(key: &str) -> Vec<&'static str> {
    OUTCOMES.iter().find(|(k, _)| *k == key).unwrap().1.to_vec()
}

#[test]
fn the_verdict_words_are_what_the_opencode_parser_reads() {
    const RUN_RECORD: &str = "integrations/opencode/plugin/run-record.mjs";
    let ok = node(
        RUN_RECORD,
        "return [...words, 'banana'].map(w => m.hasVerdictLine(`Verdict: ${w}`))",
        &json!(words("ok")),
    );
    let mut expected = vec![json!(true); words("ok").len()];
    expected.push(json!(false));
    assert_eq!(
        ok,
        json!(expected),
        "each ok word is recognised, an invented one is not"
    );
    for (key, token) in [
        ("concern", "Warning"),
        ("bad", "Block"),
        ("incomplete", "INCOMPLETE (not run)"),
    ] {
        let parsed = node(
            RUN_RECORD,
            "return words.map(w => m.parseVerdict(w))",
            &json!(words(key)),
        );
        assert_eq!(parsed, json!(vec![token; words(key).len()]), "{key}");
    }
    let keys: Vec<&str> = OUTCOMES.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        keys,
        ["ok", "concern", "bad", "incomplete"],
        "every row is run above"
    );
}

#[test]
fn the_rubric_required_evidence_phrase_is_the_marker_the_runtime_reads() {
    let marker = node(
        "integrations/shared/audit-evidence.mjs",
        "return m.EVIDENCE_MARKER",
        &json!([]),
    );
    assert_eq!(EVIDENCE, [("field", ["Evidence:"].as_slice())]);
    assert_eq!(marker, json!(EVIDENCE[0].1[0]));
}
