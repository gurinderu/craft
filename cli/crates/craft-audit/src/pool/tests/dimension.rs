//! A dimension's findings in the pool: each names its dimension, is verified under the profile of
//! its file, and an unused-crate candidate is judged at any severity, batched as a Medium.

use craft_step::TaskState;
use serde_json::{Value, json};

use super::task;
use crate::kind::AuditKind;
use crate::pool::{batches, candidate, pool, verified};

fn dimension(name: &str, findings: &[Value]) -> crate::state::Task {
    let answer = json!({"findings": findings, "evidence": "Evidence: x"});
    task(
        AuditKind::Dimension { name: name.into() },
        TaskState::Answered,
        Some(answer),
    )
}

fn at(file: &str, source: &str, sev: &str) -> Value {
    json!({"file": file, "source": source, "severity": sev, "title": "t"})
}

#[test]
fn a_dimensions_finding_names_the_dimension_and_its_files_profile_else_its_languages() {
    let scout = crate::report::tests::state(&["src/a.rs", "web/b.py"]).scout;
    let tasks = [
        dimension(
            "architecture",
            &[at("src/a.rs", "mine", "Low"), at("gone.txt", "", "Low")],
        ),
        dimension(
            "rust-deps",
            &[at("Cargo.lock", "", "Low"), at("web/b.py", "", "Low")],
        ),
    ];
    let got: Vec<(String, Value)> = pool(&[], &tasks, &scout)
        .into_iter()
        .map(|p| (p.profile, p.finding["source"].clone()))
        .collect();
    assert_eq!(
        got,
        [
            ("rust".to_owned(), json!("architecture")),
            ("general".to_owned(), json!("architecture")),
            ("rust".to_owned(), json!("rust-deps")),
            ("general".to_owned(), json!("rust-deps")),
        ]
    );
}

#[test]
fn an_unused_crate_candidate_is_verified_at_any_severity_and_batched_with_the_mediums() {
    let cand = at("Cargo.toml", "rust-unused-crates", "Low");
    assert!(candidate(&cand) && verified(&cand));
    let other = at("Cargo.toml", "rust-deps", "Low");
    assert!(!candidate(&other) && !verified(&other));
    let scout = crate::report::tests::state(&["src/a.rs"]).scout;
    let tasks = [dimension(
        "rust-unused-crates",
        &[
            at("src/a.rs", "", "Low"),
            at("src/a.rs", "", "Info"),
            at("src/a.rs", "", "High"),
        ],
    )];
    let found = pool(&[], &tasks, &scout);
    assert_eq!(
        batches(&found, &tasks),
        [
            ("rust".to_owned(), vec![2]),
            ("rust".to_owned(), vec![0, 1])
        ]
    );
}
