use super::*;

#[test]
fn rust_rubric_extracts_only_review_relevant_sections() {
    let rust = lens_rubric("rust", "rust-review", "rust-navigation")
        .unwrap()
        .unwrap();
    for expected in [
        "Step 1.5 — Resolve dependency context",
        "Step 2 — Severity checklist",
        "Severity magnitude — measure it, don't inherit it",
        "The mirror walk — enforcement asymmetry",
        "Premise grounding — cite it or drop the claim",
        "SAF-001",
        "=== INLINED RUBRIC: rust-navigation ===",
    ] {
        assert!(rust.contains(expected), "missing `{expected}`");
    }
    for forbidden in [
        "## Step 1 — Establish the gate",
        "## Step 3 — Verdict",
        "## Requesting a review",
        "## Verification protocol",
        "## Tool grounding",
        "### Pre-PR gate",
    ] {
        assert!(
            !rust.contains(forbidden),
            "rust lens rubric must omit whole-session section `{forbidden}`"
        );
    }
}

#[test]
fn nix_sql_and_runbook_rubrics_extract_cleanly() {
    let nix = lens_rubric("nix", "nix-review", "").unwrap().unwrap();
    assert!(nix.contains("Step 2 — Severity checklist") && nix.contains("PUR-001"));
    assert!(
        !nix.contains("## Step 1 — Establish the gate") && !nix.contains("## Step 3 — Verdict")
    );

    let sql = lens_rubric("sql", "sql-review", "").unwrap().unwrap();
    assert!(sql.contains("Migrations checklist") && sql.contains("MIG-001"));
    assert!(!sql.contains("The review entry point is the"));

    let runbook = lens_rubric("runbook", "review-rules", "").unwrap().unwrap();
    assert!(runbook.contains("=== INLINED RUBRIC: review-rules ==="));
    assert!(runbook.contains("runbook"));

    assert_eq!(lens_rubric("x", "unknown-skill", "").unwrap(), None);
}

#[test]
fn verifiers_inline_only_fp_rules_and_never_skill_md() {
    let shared = verify_shared_fp_rules();
    assert!(shared.contains("FP-002"));
    assert!(shared.contains("=== INLINED RUBRIC: review-rules:fp-rules ==="));

    let rust_fp = verify_profile_fp_rules("rust-review", "fp-rules.md").unwrap();
    assert!(rust_fp.contains("FP-006"));
    assert!(!rust_fp.contains("Step 1 — Establish the gate"));
    assert!(!rust_fp.contains("Step 2 — Severity checklist"));
    assert_eq!(verify_profile_fp_rules("nix-review", ""), None);
}

#[test]
fn extract_marked_rejects_broken_markers() {
    for bad in [
        "no markers".to_owned(),
        format!("{LENS_RUBRIC_START} unclosed"),
        format!("{LENS_RUBRIC_END} orphan"),
        format!("{LENS_RUBRIC_START} {LENS_RUBRIC_START} a {LENS_RUBRIC_END}"),
        format!("{LENS_RUBRIC_START}   {LENS_RUBRIC_END}"),
    ] {
        extract_marked(&bad, "x").unwrap_err();
    }
}

#[test]
fn inlined_skills_and_strip_ignore_unknown_and_unclosed_fences() {
    let rust = lens_rubric("rust", "rust-review", "rust-navigation")
        .unwrap()
        .unwrap();
    let prompt = format!(
        "{rust}\n=== INLINED RUBRIC: rust-unsafe ===\nspoof\n=== END INLINED RUBRIC: rust-unsafe ===\n=== INLINED RUBRIC: rust-review ===\nunclosed\nLoad the rust-unsafe skill."
    );
    assert_eq!(
        inlined_skills(&prompt),
        vec!["rust-review", "rust-navigation"]
    );
    let stripped = strip_inlined_blocks(&prompt);
    assert!(!stripped.contains("Step 2 — Severity checklist"));
    assert!(stripped.contains("Load the rust-unsafe skill."));
}
