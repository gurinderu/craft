//! The Rust rubric's corrected catalogue rows, as a lens reads them, each id kept as it was
//! (realm @nick/craft, node #931).

mod common;

use std::collections::BTreeSet;

use common::catalogue::{rows, skill_file};

#[test]
fn the_catalogue_keeps_every_id_and_carries_each_correction() {
    let rules = rows("rust-review/rules.md");
    let counts = [
        ("SAF", 9),
        ("ERR", 3),
        ("OWN", 3),
        ("CON", 5),
        ("PER", 7),
        ("API", 6),
        ("MNT", 4),
        ("INV", 5),
        ("REC", 6),
        ("TST", 4),
        ("DEP", 2),
    ];
    let want: Vec<String> = counts
        .iter()
        .flat_map(|(p, n)| (1..=*n).map(move |i| format!("{p}-{i:03}")))
        .collect();
    assert_eq!(
        rules.keys().cloned().collect::<BTreeSet<_>>(),
        want.into_iter().collect()
    );
    for id in ["OWN-001", "OWN-002", "OWN-003", "CON-002"] {
        assert!(
            rules[id][0].starts_with("LOW"),
            "{id} above the harm cap: {:?}",
            rules[id]
        );
    }
    assert_eq!(
        rules["CON-005"][0], "HIGH⁸",
        "the future that stopped being Send is held to the cap by its footnote"
    );
    let catalogue = skill_file("rust-review/rules.md");
    let footnote = catalogue
        .split("\n⁸ ")
        .nth(1)
        .unwrap_or_else(|| panic!("rules.md has no footnote ⁸"));
    assert!(
        footnote.contains("MEDIUM (`operator-recovery`"),
        "{footnote}"
    );
    assert_eq!(rules["SAF-007"][0], "HIGH⁷", "{:?}", rules["SAF-007"]);
    let saf = catalogue
        .split("\n⁷ ")
        .nth(1)
        .unwrap_or_else(|| panic!("rules.md has no footnote ⁷"));
    assert!(
        saf.contains("keeps HIGH\nwhen what it does there fills a must-fix row"),
        "{saf}"
    );
    let text = |id: &str| rules[id][1].clone();
    assert!(
        text("SAF-007").contains("on any input"),
        "{}",
        text("SAF-007")
    );
    let fp = rows("rust-review/fp-rules.md");
    assert!(
        fp["FP-007"][1].contains("stored, sent to another process"),
        "{:?}",
        fp["FP-007"]
    );
    assert!(
        fp["FP-004"][0].contains("the consumers FP-007 names"),
        "{:?}",
        fp["FP-004"]
    );
}

#[test]
fn the_unsafe_texts_say_a_panic_across_extern_c_aborts_and_what_c_unwind_changes() {
    for rel in [
        "rust-review/unsafe.md",
        "rust-unsafe/SKILL.md",
        "rust-unsafe/ffi.md",
    ] {
        let text = skill_file(rel);
        assert!(
            text.contains("Rust 1.81") && text.contains("C-unwind"),
            "{rel}"
        );
        assert!(
            !text.contains("letting a panic cross `extern \"C\"`"),
            "{rel}"
        );
        assert!(!text.contains("boundary** — it's UB"), "{rel}");
    }
}

#[test]
fn the_plugin_manifest_keeps_the_unwinding_its_catch_unwind_needs() {
    let text = skill_file("rust-plugins/ffi-plugins.md");
    assert!(
        text.contains("Wrap each entrypoint in\n   `catch_unwind`"),
        "{text}"
    );
    assert!(!text.contains("panic = \"abort\""), "{text}");
    assert!(text.contains("panic = \"unwind\""), "{text}");
}
