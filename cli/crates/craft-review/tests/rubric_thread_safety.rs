//! CON-005 and MNT-004 as the catalogue and the checklist state them, and the footnotes that cap
//! CON-005 and CON-002, each id kept as it was (realm @nick/craft, node #931).

#![expect(
    clippy::panic,
    reason = "the helper is a step of the tests, failing loudly like them"
)]

mod common;

use common::catalogue::{flat, footnote, rows, send_and_sync, skill_file};

/// The checklist line of `rust-review/SKILL.md` that begins with `head`, its lines joined.
fn checklist(head: &str) -> String {
    let text = skill_file("rust-review/SKILL.md");
    let line = text
        .lines()
        .find(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("SKILL.md has no line starting {head}"));
    flat(line)
}

fn holds_send_and_sync_apart(text: &str) {
    assert!(!text.contains("`unsafe impl Send`/`Sync`"), "{text}");
    let (send, sync) = send_and_sync(text);
    for thread_bound in ["`Rc`", "`MutexGuard`", "thread-affine FFI handle"] {
        assert!(send.contains(thread_bound), "{thread_bound}: {send}");
    }
    assert!(send.contains("uniquely owns"), "{send}");
    assert!(
        !send.contains("Cell"),
        "a Cell is Send when its value is: {send}"
    );
    for shared in ["`Cell`", "`RefCell`", "through `&self`"] {
        assert!(sync.contains(shared), "{shared}: {sync}");
    }
}

#[test]
fn con_005_holds_send_and_sync_each_to_its_own_condition() {
    let rules = rows("rust-review/rules.md");
    assert_eq!(rules["CON-005"][0], "HIGH⁸");
    holds_send_and_sync_apart(&rules["CON-005"][1]);
    assert!(
        rules["CON-005"][1].contains("compile error the gate catches"),
        "{}",
        rules["CON-005"][1]
    );
    holds_send_and_sync_apart(&checklist("- Thread-safety claimed, not proven"));
}

#[test]
fn mnt_004_sends_every_cast_no_from_covers_to_correctness() {
    let rules = rows("rust-review/rules.md");
    let row = &rules["MNT-004"][1];
    let prose = checklist("- **Needless optionality / casts**");
    for text in [row.as_str(), prose.as_str()] {
        for want in [
            "where no `From` impl exists",
            "narrowing",
            "sign-changing",
            "same-width",
            "correctness finding",
            "a lossless `as` that `From` covers",
        ] {
            assert!(text.contains(want), "{want}: {text}");
        }
    }
}

#[test]
fn the_footnotes_hold_a_lost_send_and_a_growing_channel_to_the_rows_they_fill() {
    let lost_send = footnote("rust-review/rules.md", '⁸');
    assert!(
        lost_send.contains("only where something in the workspace requires the bound"),
        "{lost_send}"
    );
    let channel = footnote("rust-review/rules.md", '⁶');
    assert!(
        channel.contains("the first row it fills in `severity.md`'s order"),
        "{channel}"
    );
    let outage = channel.find("`outage`").unwrap_or(usize::MAX);
    let recovery = channel.find("`operator-recovery`").unwrap_or(0);
    assert!(outage < recovery, "outage is read first: {channel}");
}
