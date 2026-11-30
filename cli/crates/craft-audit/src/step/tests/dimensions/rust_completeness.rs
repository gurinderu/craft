//! Rust tests/docs and contracts participate in the ordinary dimension protocol.

use super::{
    Fake, Said, answer, args, clean_but, dimension_ids, finding, ids, next, open, report_path,
    rust, scratch, seen, state,
};
use craft_review::agent::AgentKind;
use craft_step::Model;
use serde_json::json;

#[test]
fn rust_completeness_dimensions_are_selected_once_with_their_models_and_rubrics() {
    let s = rust(
        "pub fn f() {}\n",
        "[package]\nname = \"p\"\npublish = false\n",
    );
    let step = open(&s, args(Some(1)), &Fake::default());
    let st = state(&s);
    for (name, model, agent) in [
        ("rust-tests-cov", Model::Sonnet, None),
        ("rust-contracts", Model::Opus, Some(AgentKind::RustReviewer)),
    ] {
        let id = format!("dimension-1-{name}");
        assert_eq!(dimension_ids(&step).iter().filter(|d| **d == id).count(), 1);
        let task = st.tasks.iter().find(|t| t.id == id).unwrap();
        assert_eq!(task.model, model);
        assert_eq!(task.agent_type, agent);
        assert!(task.prompt.contains(&format!("the **{name}** dimension")));
        assert!(
            task.schema["required"]
                .as_array()
                .unwrap()
                .contains(&json!("evidence"))
        );
    }
    let non_rust = scratch(&["app.py"]);
    let plain = open(&non_rust, args(None), &Fake::default());
    assert!(!dimension_ids(&plain).iter().any(|d| d.contains("rust-")));
}

#[test]
fn rust_completeness_findings_join_the_pool_and_medium_goes_to_a_rust_verifier() {
    for name in ["rust-tests-cov", "rust-contracts"] {
        let s = rust(
            "pub fn f() {}\n",
            "[package]\nname = \"p\"\npublish = false\n",
        );
        let w = Fake::default();
        let step = open(&s, args(None), &w);
        let id = format!("dimension-1-{name}");
        assert!(ids(&step).contains(&id), "{name} was never dispatched");
        clean_but(&s.run, &step, &[&id]);
        answer(&s.run, &id, &seen(&[finding("Medium", "src/lib.rs")]));
        let verify = next(&s.run, &w, &Said::default());
        assert_eq!(ids(&verify), ["verify-1-0"], "{name}: {verify}");
        let st = state(&s);
        let task = st.tasks.iter().find(|t| t.id == "verify-1-0").unwrap();
        assert!(
            matches!(&task.kind, crate::kind::AuditKind::Verify { profile, .. } if profile == "rust")
        );
        let pool = crate::pool::pool(&st.seeds, &st.tasks, &st.scout);
        assert_eq!(pool[0].finding["source"], name);
    }
}

#[test]
fn rust_completeness_no_tools_or_no_graph_is_not_a_clean_pass() {
    for (name, why) in [
        ("rust-tests-cov", "no cargo"),
        ("rust-contracts", "metadata unavailable"),
    ] {
        let s = rust(
            "pub fn f() {}\n",
            "[package]\nname = \"p\"\npublish = false\n",
        );
        let w = Fake::default();
        let step = open(&s, args(None), &w);
        let id = format!("dimension-1-{name}");
        assert!(ids(&step).contains(&id));
        clean_but(&s.run, &step, &[&id]);
        answer(
            &s.run,
            &id,
            &json!({"lens": name, "findings": [],
            "evidence": "Evidence: attempted command; unavailable",
            "blocked": {"couldNotLook": true, "what": why}}),
        );
        let done = next(&s.run, &w, &Said::default());
        assert_eq!(done["verdict"], "Warning (INCOMPLETE)");
        let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
        assert!(
            report.contains(&format!(
                "{name}: NOT RUN (it said it could not run: {why})"
            )),
            "{report}"
        );
    }
}
