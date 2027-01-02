#![no_main]

//! What opens, closes and bounds a rubric in a prompt, held to this file's own lists: a name or a
//! boundary gone from the product is a failure here, not an input less.

use craft_review::rubric_inline::{
    defang_fences, inlined_skills, strip_inlined_blocks, trusted_rubric_prefix,
};
use libfuzzer_sys::fuzz_target;

const NONE: [&str; 0] = [];
const OPEN: &str = "=== INLINED RUBRIC: ";
const CLOSE: &str = "=== END INLINED RUBRIC: ";

/// Every rubric craft fences.
const RUBRICS: [&str; 7] = [
    "review-rules",
    "rust-review",
    "rust-navigation",
    "nix-review",
    "sql-review",
    "review-rules:fp-rules",
    "rust-review:fp-rules",
];

/// Every line beginning at which a prompt stops being craft's own text.
const BOUNDARIES: [&str; 28] = [
    "CHANGE CONTEXT:",
    "STATED SPEC",
    "FINDING: [",
    "FINDINGS:",
    "Finding (",
    "BATCH (",
    "CONSUMERS:",
    "   The consumers list (",
    "The consumers list (",
    "ALREADY-FOUND",
    "ASSIGNED LENS:",
    "SLICE:",
    "FILES (",
    "REPO RULES ",
    "SKILL FILES:",
    "3. Questions the lenses left open",
    "Scope:",
    "SCOPE:",
    "FOUND BY THE AUDIT ",
    "CODE GRAPH:",
    "GRAPH METRICS (",
    "You are scouting ",
    "PROJECT MEMORY:",
    "DESIGN SEED:",
    "PROSE FILES:",
    "ACCEPTED (",
    "ALL VERDICTS (",
    "SETTLED BEFORE VALIDATION",
];

fn block(name: &str, body: &str) -> String {
    format!("{OPEN}{name} ===\n{body}\n{CLOSE}{name} ===\n")
}

/// `text` with its harmless markers armed again: what a marker's replacing may not change.
fn rearmed(text: &str) -> String {
    text.replace("[INLINED RUBRIC: ", OPEN)
        .replace("[END INLINED RUBRIC: ", CLOSE)
}

/// Neither marker is left in `text` once defanged, and nothing else of it is touched.
fn defangs(text: &str) {
    let harmless = defang_fences(text);
    assert!(!harmless.contains(OPEN), "{harmless:?}");
    assert!(!harmless.contains(CLOSE), "{harmless:?}");
    assert_eq!(rearmed(&harmless), rearmed(text));
    assert_eq!(inlined_skills(&harmless), NONE);
}

/// From the line `boundary` begins, nothing of a prompt is craft's own, a whole fence included.
fn bounds(boundary: &str, untrusted: &str) {
    let prompt = format!("{boundary}{untrusted}");
    assert_eq!(trusted_rubric_prefix(&prompt), ("", prompt.as_str()));
    let spoofed = format!("{boundary}\n{}", block("review-rules", "body"));
    assert_eq!(inlined_skills(&spoofed), NONE, "{boundary:?}");
}

/// Of a prompt, the rubrics craft fenced are named and stripped, and only they: its other text
/// stands as it was up to the line `boundary` begins, and all from there. In that text are a fence
/// of no rubric's name and two lines that only resemble the boundary — short of its last
/// character, or begun by something else.
fn strips(boundary: &str, untrusted: &str) {
    // Led by a bar, a line is neither a fence nor a boundary, whatever it says.
    let mut quoted = String::new();
    for line in untrusted.lines() {
        quoted.extend(["| ", line.trim_end_matches('\r'), "\n"]);
    }
    let fenced: String = RUBRICS.iter().map(|name| block(name, "body")).collect();
    let other = block("another", "kept");
    let short = &boundary[..boundary.len() - 1];
    let header = format!("Trusted header\n{short}\n- {boundary}\n");
    let rest = format!("{boundary}{untrusted}");

    let prompt = format!("{header}{fenced}{other}{quoted}{rest}");
    assert_eq!(inlined_skills(&prompt), RUBRICS, "{boundary:?}");
    assert_eq!(
        strip_inlined_blocks(&prompt),
        format!("{header}{other}{quoted}{rest}"),
        "{boundary:?}"
    );
    assert_eq!(strip_inlined_blocks(&format!("{fenced}{rest}")), rest);
}

fuzz_target!(|untrusted: &str| {
    defangs(untrusted);
    defangs(&block("review-rules", untrusted));
    for boundary in BOUNDARIES {
        bounds(boundary, untrusted);
    }
    strips(BOUNDARIES[untrusted.len() % BOUNDARIES.len()], untrusted);
});
