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

/// The block of `n` records over `src/a.rs`, the newest first.
fn block_of(n: usize) -> String {
    let records = (0..n)
        .map(|i| {
            let when = format!("2026-{:02}-{:02}", 1 + i / 28, 1 + i % 28);
            rec(
                &format!("d{i:02}"),
                RecordKind::Decision,
                "src/a.rs",
                &when,
                &["src/a.rs"],
            )
        })
        .collect();
    lens_block(&Slot { records }, "", "errors").unwrap()
}

#[test]
fn up_to_twenty_cut_records_are_named_and_more_are_marked_as_more() {
    let twenty = block_of(28);
    assert!(twenty.contains("20 more record(s)"), "{twenty}");
    assert!(twenty.contains(", d00\n"), "{twenty}");
    assert!(!twenty.contains('…'), "{twenty}");
    let more = block_of(29);
    assert!(more.contains("21 more record(s)"), "{more}");
    assert!(more.contains(", d01, …"), "{more}");
    assert!(!more.contains("d00,") && !more.contains(", d00"), "{more}");
}
