use super::*;

#[test]
fn recall_names_unchanged_audited_files_even_beyond_the_first_pass_budget() {
    let (s, _) = committed(&["src/one.py", "src/two.js", "outside.py"]);
    let w = Fake::default();
    let mut a = recalling();
    a.paths = vec!["src".into()];
    a.lens_agents = Some(1);
    let start = open(&s, a, &w);
    let saved = state::load(&s.run).unwrap();
    let recall = saved
        .tasks
        .iter()
        .find(|t| matches!(t.kind, AuditKind::Recall { .. }))
        .unwrap();
    for file in ["src/one.py", "src/two.js"] {
        assert!(
            recall.prompt.contains(&format!("- {file}")),
            "{}",
            recall.prompt
        );
    }
    assert!(!recall.prompt.contains("outside.py"));
    assert!(recall.prompt.contains("including unchanged files"));
    assert_eq!(start["tasks"].as_array().unwrap().len(), 2);
}
