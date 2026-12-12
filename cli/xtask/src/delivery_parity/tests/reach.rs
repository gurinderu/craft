//! What a body reaches: whole words, the rubric phrase and not the token, the body and not the frontmatter.

use std::path::Path;

use super::super::agents::Agents;
use super::super::compare::describe;
use super::super::reach::{reported, strip_frontmatter};
use super::super::tables::{
    EVIDENCE, OUTCOMES, PORT_ONLY_BY_DESIGN, REAL, REQUIREMENTS, Tables, UNPAIRED_BY_DESIGN,
};
use super::super::{NAME, run};
use super::{MACHINE_LINE, VERDICT, parity, real, tables};
use crate::scratch;

fn outcomes(body: &str) -> Vec<&'static str> {
    reported(body, OUTCOMES)
}

#[test]
fn a_rubric_word_is_not_found_inside_a_longer_one_nor_against_a_hyphen() {
    for body in [
        "Blocking issues are listed below.",
        "The design is At-risky at best.",
        "Cleanup is pending.",
        "Rate it Semi-Clean for now.",
        "See the Block-list policy.",
        "Rate it _Clean.",
    ] {
        assert!(outcomes(body).is_empty(), "{body}");
    }
    assert_eq!(outcomes("Rate it **At-risk**."), ["bad"]);
    assert_eq!(outcomes("Clean"), ["ok"]);
    assert_eq!(outcomes("Semi-Clean, then Clean."), ["ok"]);
}

#[test]
fn the_bare_token_is_not_the_rubric_phrase() {
    assert!(outcomes(MACHINE_LINE).is_empty());
    assert_eq!(
        outcomes("report `INCOMPLETE (not run)` and stop"),
        ["incomplete"]
    );
    assert!(outcomes("approve and clean").is_empty(), "case-sensitive");
}

#[test]
fn only_a_leading_byte_order_mark_is_dropped() {
    assert_eq!(reported("\u{FEFF}Evidence: yes", EVIDENCE), ["field"]);
    assert!(reported("intro Ev\u{FEFF}idence: yes", EVIDENCE).is_empty());
}

#[test]
fn only_a_frontmatter_block_opening_the_body_is_stripped() {
    assert_eq!(
        reported("Evidence: yes\n---\na\n---\nrest", EVIDENCE),
        ["field"]
    );
    assert!(reported("---\ndescription: Evidence: x\n---\nbody", EVIDENCE).is_empty());
    for (text, body) in [
        ("---\r\nd: x\r\n---\r\nbody", "body"),
        (" \t\n\n---\nd\n---\nbody", "body"),
        ("---\n---\nbody", "---\n---\nbody"),
        ("---\n\n---\nbody", "body"),
        ("x\n---\nd\n---\nbody", "x\n---\nd\n---\nbody"),
        (" x\n---\nd\n---\nb", " x\n---\nd\n---\nb"),
        ("---\nunclosed", "---\nunclosed"),
        ("---\nd\n----\nb\n---\nc", "c"),
    ] {
        assert_eq!(strip_frontmatter(text), body, "{text:?}");
    }
}

#[test]
fn an_empty_body_reaches_nothing() {
    assert!(reported("", &[("k", &["Stryker"])]).is_empty());
}

/// The real OpenCode rust-reviewer with every INCOMPLETE of its body (not its frontmatter) turned to APPROVE.
fn gutted(port: &Agents) -> String {
    let real = port.get("rust-reviewer").unwrap();
    let open = real.find("---\n").unwrap() + 4;
    let end = open + real.get(open..).unwrap().find("\n---\n").unwrap() + 5;
    let (front, body) = real.split_at(end);
    format!("{front}{}", body.replace("INCOMPLETE", "APPROVE"))
}

#[test]
fn the_gate_reads_the_body_and_a_prefix_before_the_frontmatter_does_not_mask_it() {
    let (root, port) = real();
    let gutted = gutted(&port);
    for prefix in ["", "\u{FEFF}", "\n", "  \n\n"] {
        let problems = parity(
            &root,
            &port.replaced("rust-reviewer", &format!("{prefix}{gutted}")),
            UNPAIRED_BY_DESIGN,
        );
        assert!(
            problems.iter().any(|p| p.contains("rust-reviewer")),
            "{prefix:?}: {problems:?}"
        );
    }
    let healthy = format!("\u{FEFF}{}", port.get("rust-reviewer").unwrap());
    let problems = describe(&root, &port.replaced("rust-reviewer", &healthy), &REAL).problems;
    assert!(
        problems.is_empty(),
        "a BOM on a healthy port manufactures nothing: {problems:?}"
    );
}

#[test]
fn the_repository_is_in_parity_and_its_registry_is_the_outcome_run_widened() {
    let (root, port) = real();
    assert!(!root.is_empty());
    assert_eq!(
        REQUIREMENTS[0],
        ("verdict", OUTCOMES),
        "OUTCOMES is the registry's verdict group"
    );
    assert!(REAL.exemptions.is_empty());
    let verdict = Tables {
        port_only: PORT_ONLY_BY_DESIGN,
        ..tables(UNPAIRED_BY_DESIGN, VERDICT, &[])
    };
    assert!(describe(&root, &port, &verdict).problems.is_empty());
    let full = describe(&root, &port, &REAL);
    assert!(
        full.problems.is_empty() && !full.malformed,
        "{:?}",
        full.problems
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let r = scratch::run(run, &repo, &[]);
    assert_eq!((r.code, r.err.as_str()), (0, ""));
    assert!(
        scratch::run(run, &repo, &["x"])
            .err
            .starts_with(&format!("{NAME}: "))
    );
}
