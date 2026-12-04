//! The gate in the report: a red one's line under the verdict and every lens it kept from running,
//! an unknown one's reason there, and its `## Gate` section after what was read, before the findings.

use craft_review::gate::{Gate, Status, Track};
use serde_json::json;

use super::super::{answered, settled, state};
use crate::plan::jobs;
use crate::report::{markdown, summary};
use crate::scout::profiles;

fn gate(status: Status) -> Gate {
    Gate {
        tracks: vec![Track {
            profile: "rust".into(),
            status,
            failed_checks: vec!["clippy (Cargo.toml): cannot find value at a.rs:1".into()],
            provenance: "`cargo clippy`: ran".into(),
            ..Track::default()
        }],
        whole: true,
        ..Gate::default()
    }
}

#[test]
fn a_red_gate_says_its_line_under_the_verdict_reads_nothing_and_names_each_lens_not_run() {
    let mut s = state(&["a.rs"]);
    s.gate = gate(Status::Fail);
    let sum = summary(&s, &profiles().unwrap());
    let md = markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert!(
        md.contains("## Verdict\n\n**Block**\n\n⛔ Block — mechanical gate is red (rust). Fix the gate and start a new audit: no lens ran over it.\n\n- Files: none of 1 read, of 2 tracked: no lens ran, as the mechanical gate is red (see Gate below)."),
        "{md}"
    );
    let lenses: Vec<String> = jobs(&s.scout, &profiles().unwrap())
        .into_iter()
        .map(|j| j.lens)
        .collect();
    assert!(
        md.contains(&format!(
            "- Lenses of rust NOT RUN (gate red): {}.\n",
            lenses.join(", ")
        )),
        "{md}"
    );
    assert!(
        !md.contains("Unread:") && !md.contains("Lens agents:"),
        "{md}"
    );
    let at = |t: &str| md.find(t).unwrap();
    assert!(
        at("NOT RUN (gate red)") < at("## Gate\n\n- **rust**: FAIL"),
        "{md}"
    );
    assert!(
        md.contains("  - Failed: clippy (Cargo.toml): cannot find value"),
        "{md}"
    );
}

#[test]
fn an_unknown_gate_says_why_under_the_verdict_and_its_section_sits_before_the_findings() {
    let mut s = state(&["a.rs"]);
    s.gate = gate(Status::Unknown);
    s.gate.tracks[0].failed_checks.clear();
    s.gate.tracks[0].unanswered = vec!["semgrep is not installed".into()];
    let all = jobs(&s.scout, &profiles().unwrap());
    s.tasks = all.iter().map(|j| answered(j, &json!([]))).collect();
    let sum = summary(&s, &profiles().unwrap());
    let mut sum = sum;
    sum.settled = vec![settled("Medium", "confirmed")];
    let md = markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert!(
        md.contains(&format!("**{}**\n\n⚠️ At most Warning — the gate was not established locally (rust: unknown); semgrep is not installed", sum.verdict)),
        "{md}"
    );
    let at = |t: &str| md.find(t).unwrap();
    assert!(at("- Files: 1 of 1 read") < at("## Gate\n\n"), "{md}");
    assert!(at("## Gate\n\n") < at("## Confirmed"), "{md}");
}

/// The gate's line says what its tools said: it reaches the report plain (realm @nick/craft, node
/// #858).
#[test]
fn the_gate_s_line_is_plain_on_the_report() {
    let s = super::state(&["a.rs"]);
    let mut sum = crate::report::summary(&s, &crate::scout::profiles().unwrap());
    sum.gate.line = Some("\u{1b}]0;x\u{7}rust: \u{1b}[31mred\u{1b}[0m".into());
    let md = crate::report::markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert!(md.contains("\n\nrust: red\n\n"), "{md}");
    assert!(!md.contains('\u{1b}') && !md.contains('\u{7}'), "{md:?}");
}
