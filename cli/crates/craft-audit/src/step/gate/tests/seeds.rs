//! The gate's tool seeds reach the lenses of their own files and, at Medium and above, a verifier
//! told how the gate ran the tool; a lens's finding is told no such thing.

use std::path::Path;

use serde_json::{Value, json};

use super::{open, read, record, semgrep};
use crate::step::Said;
use crate::step::tests::{Fake, answer, clean, found, ids, next, scratch};

#[test]
fn a_tool_seed_reaches_the_lenses_of_its_files_and_its_verifier_with_the_gate_provenance() {
    let (s, tools) = (
        scratch(&["src/a.rs", "src/b.rs", ".semgrep/rules.yml"]),
        tempfile::tempdir().unwrap(),
    );
    semgrep(tools.path());
    let first = open(&s, tools.path());
    let tasks = first["tasks"].as_array().unwrap();
    let prompt = |t: &Value| read(Path::new(t["promptFile"].as_str().unwrap()));
    let on_a = tasks
        .iter()
        .find(|t| prompt(t).contains("- `src/a.rs`"))
        .unwrap();
    let said = prompt(on_a);
    assert!(
        said.contains("ALREADY-FOUND") && said.contains("src/a.rs:1 unwrap in library code"),
        "{said}"
    );
    let on_b = tasks
        .iter()
        .find(|t| prompt(t).contains("- `src/b.rs`"))
        .unwrap();
    assert!(
        !prompt(on_b).contains("ALREADY-FOUND"),
        "a lens of another file is told nothing"
    );
    clean(&s.run, &first);
    let verify = next(&s.run, &Fake::default(), &Said::default());
    assert_eq!(verify["phase"], "verify", "{verify}");
    let v = read(Path::new(
        verify["tasks"][0]["promptFile"].as_str().unwrap(),
    ));
    assert!(v.contains("unwrap in library code"), "{v}");
    assert!(v.contains("The gate invoked the tools as: \""), "{v}");
    assert!(v.contains("`semgrep scan --json"), "{v}");
    let vote = json!({"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true,
        "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": true,
        "confirmedHarmLevel": "outage", "reason": "semgrep says so again"});
    answer(
        &s.run,
        ids(&verify)[0].as_str(),
        &json!({"verdicts": [vote]}),
    );
    let done = next(&s.run, &Fake::default(), &Said::default());
    assert_eq!(done["verdict"], "Warning", "{done}");
    let rec = record(&s);
    assert_eq!(rec["gate"]["tracks"][0]["seeds"], 1, "{rec}");
    assert_eq!(rec["findings"]["bySeverity"]["Medium"], 1, "{rec}");
}

#[test]
fn a_lens_finding_verified_beside_no_seed_is_told_no_gate() {
    let (s, tools) = (scratch(&["src/a.rs"]), tempfile::tempdir().unwrap());
    let first = open(&s, tools.path());
    let lens = ids(&first);
    let f = crate::step::tests::finding("Medium", "src/a.rs");
    answer(&s.run, &lens[0], &found(&[f]));
    for id in &lens[1..] {
        answer(&s.run, id, &found(&[]));
    }
    let verify = next(&s.run, &Fake::default(), &Said::default());
    let v = read(Path::new(
        verify["tasks"][0]["promptFile"].as_str().unwrap(),
    ));
    assert!(!v.contains("The gate invoked the tools"), "{v}");
}
