//! The Rust rubric's corrected catalogue rows, as a lens reads them, each id kept as it was
//! (realm @nick/craft, node #931).

#![expect(
    clippy::panic,
    clippy::indexing_slicing,
    reason = "the helpers are steps of the tests, failing loudly like them"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn skill_file(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../skills")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Each catalogue row of `rel` as its id and the cells after it.
fn rows(rel: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for line in skill_file(rel).lines() {
        let cells: Vec<String> = line.split(" | ").map(|c| c.trim().to_owned()).collect();
        let Some(id) = cells.first().and_then(|c| c.strip_prefix("| **")) else {
            continue;
        };
        let id = id.trim_end_matches("**").to_owned();
        assert!(
            out.insert(id.clone(), cells[1..].to_vec()).is_none(),
            "{rel}: {id} twice"
        );
    }
    out
}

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
    assert!(
        text("CON-005").contains("`unsafe impl Send`/`Sync`"),
        "{}",
        text("CON-005")
    );
    assert!(
        text("CON-005").contains("compile error the gate catches"),
        "{}",
        text("CON-005")
    );
    assert!(
        text("MNT-004").contains("A narrowing `as`"),
        "{}",
        text("MNT-004")
    );
    assert!(
        text("MNT-004").contains("correctness finding"),
        "{}",
        text("MNT-004")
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
fn rust_unsafe_says_a_panic_across_extern_c_aborts_and_what_c_unwind_changes() {
    for rel in ["rust-unsafe/SKILL.md", "rust-unsafe/ffi.md"] {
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
