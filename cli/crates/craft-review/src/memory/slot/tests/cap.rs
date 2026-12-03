use super::rec;
use crate::memory::RecordKind;
use crate::memory::slot::{Slot, SlotRecord, lens_block};

#[test]
fn past_eight_records_the_farthest_are_cut_and_named() {
    let records = (0..10)
        .map(|i| {
            rec(
                &format!("d{i}"),
                RecordKind::Decision,
                "src/a.rs",
                &format!("2026-01-{:02}", 10 + i),
                &["src/a.rs"],
            )
        })
        .collect();
    let block = lens_block(&Slot { records }, "", "errors").unwrap();
    assert_eq!(
        block
            .lines()
            .filter(|l| l.starts_with("BEGIN RECORD"))
            .count(),
        8,
        "{block}"
    );
    assert!(block.contains("BEGIN RECORD d9 (decision)"), "{block}");
    assert!(!block.contains("BEGIN RECORD d1 "), "{block}");
    assert!(
        block.contains("2 more record(s) in your slice withheld to keep this prompt small, farther from your files: d1, d0"),
        "{block}"
    );
}

#[test]
fn past_the_character_budget_records_are_cut_too() {
    // Each record's title and ground are clipped, so one takes about 950 characters: six fit.
    let records = (0..8)
        .map(|i| SlotRecord {
            title: "t".repeat(500),
            reason: "x".repeat(5000),
            ..rec(
                &format!("d{i}"),
                RecordKind::Decision,
                "src/a.rs",
                "",
                &["src/a.rs"],
            )
        })
        .collect();
    let block = lens_block(&Slot { records }, "", "errors").unwrap();
    assert_eq!(
        block
            .lines()
            .filter(|l| l.starts_with("BEGIN RECORD"))
            .count(),
        6,
        "{block}"
    );
    assert!(
        block.contains("2 more record(s) in your slice withheld"),
        "{block}"
    );
    assert!(!block.contains(&"x".repeat(601)), "{block}");
}
