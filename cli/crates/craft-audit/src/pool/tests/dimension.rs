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
        batches(&found, &tasks, &[]),
        [
            ("rust".to_owned(), vec![2]),
            ("rust".to_owned(), vec![0, 1])
        ]
    );
}

#[test]
fn only_a_dimensions_latest_answer_stands_its_earlier_findings_kept_in_place_unjudged_by_none() {
    let scout = crate::report::tests::state(&["src/a.rs"]).scout;
    let mut failed = dimension("architecture", &[at("src/a.rs", "", "High")]);
    failed.state = TaskState::Failed;
    let tasks = [
        dimension("architecture", &[at("src/a.rs", "", "High")]),
        dimension("dead-code", &[at("src/a.rs", "", "High")]),
        dimension("architecture", &[at("src/a.rs", "", "Medium")]),
        failed,
    ];
    let p = pool(&[], &tasks, &scout);
    let superseded: Vec<bool> = p.iter().map(|f| f.superseded).collect();
    assert_eq!(superseded, [true, false, false]);
    assert_eq!(crate::pool::unjudged(&p, &tasks, &[]), [1, 2]);
    let settled = crate::pool::settle(&p, &tasks);
    let sevs: Vec<&Value> = settled.iter().map(|f| &f["severity"]).collect();
    assert_eq!(sevs, [&json!("High"), &json!("Medium")]);
}

#[test]
fn a_verdict_after_a_superseded_finding_lands_on_its_own_finding() {
    let scout = crate::report::tests::state(&["src/a.rs"]).scout;
    let titled = |title: &str, sev: &str| {
        let mut f = at("src/a.rs", "", sev);
        f["title"] = json!(title);
        f["harmLevel"] = json!("outage");
        f
    };
    let judged = |i: usize, refuted: bool| {
        task(
            super::verify(vec![i]),
            TaskState::Answered,
            Some(json!({"verdicts": [super::vote(0, refuted)]})),
        )
    };
    let tasks = [
        dimension("architecture", &[titled("old", "High")]),
        dimension(
            "architecture",
            &[titled("confirmed", "High"), titled("refuted", "Medium")],
        ),
        judged(1, false),
        judged(2, true),
    ];
    let p = pool(&[], &tasks, &scout);
    assert!(p[0].superseded);
    let settled = crate::pool::settle(&p, &tasks);
    let got: Vec<(&Value, &Value)> = settled.iter().map(|f| (&f["title"], &f["tier"])).collect();
    assert_eq!(
        got,
        [
            (&json!("confirmed"), &json!("confirmed")),
            (&json!("refuted"), &json!("refuted"))
        ]
    );
}
