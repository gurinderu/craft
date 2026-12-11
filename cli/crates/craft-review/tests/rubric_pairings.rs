//! CON-005, MNT-004 and the footnotes that cap them, read by what each clause pairs, not by the
//! words it holds: an unbounded impl is the unsound case, each `Sync` bound goes with its own
//! sharing, an `as` no `From` covers is a correctness finding, and the old wording is gone (realm
//! @nick/craft, node #931).

#![expect(
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    reason = "the helpers are steps of the tests, failing loudly like them; each slice starts at a \
              match of ASCII text"
)]

mod common;

use common::catalogue::{flat, footnote, rows, send_and_sync, skill_file};

/// The three places CON-005 is stated, each with its name: the catalogue row, the checklist line,
/// the concurrency lens's brief.
fn con_005_texts() -> Vec<(&'static str, String)> {
    let skill = skill_file("rust-review/SKILL.md");
    let checklist = skill
        .lines()
        .find(|l| l.starts_with("- Thread-safety claimed, not proven"))
        .unwrap_or_else(|| panic!("SKILL.md has no CON-005 checklist line"));
    let brief = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/prompts/lens-briefs/rust-concurrency.md");
    vec![
        (
            "rules.md",
            rows("rust-review/rules.md")["CON-005"][1].clone(),
        ),
        ("SKILL.md", flat(checklist)),
        (
            "rust-concurrency.md",
            flat(&std::fs::read_to_string(&brief).unwrap_or_else(|e| panic!("{e}"))),
        ),
    ]
}

/// The clause of `text` from `marker` to the first `.`, `;` or `)` after it.
fn clause<'a>(text: &'a str, marker: &str) -> &'a str {
    let at = text
        .find(marker)
        .unwrap_or_else(|| panic!("no {marker}: {text}"));
    let rest = &text[at..];
    let end = rest.find(['.', ';', ')']).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn an_unbounded_send_impl_is_named_unsound_and_the_bounded_one_sound() {
    for (name, text) in con_005_texts() {
        let (send, _) = send_and_sync(&text);
        let unbounded = clause(&send, "`unsafe impl<T> Send`");
        assert!(
            unbounded.contains("without") && unbounded.contains("unsound"),
            "{name}: {unbounded}"
        );
        let owned = &send[send
            .find("uniquely owns")
            .unwrap_or_else(|| panic!("{name}: no uniquely owned pointer: {send}"))..];
        let owned = &owned[..owned.find("`unsafe impl<T> Send`").unwrap_or(owned.len())];
        assert!(
            owned.contains("sound only") && owned.contains("`T: Send`"),
            "{name}: the uniquely owned pointer is sound only bounded: {owned}"
        );
    }
}

#[test]
fn each_sync_bound_goes_with_its_own_sharing() {
    for (name, text) in con_005_texts() {
        let (_, sync) = send_and_sync(&text);
        let clauses: Vec<&str> = sync.split(", ").collect();
        let hands = clauses
            .iter()
            .find(|c| c.contains("hands out `&T`"))
            .unwrap_or_else(|| panic!("{name}: no clause hands out `&T`: {sync}"));
        assert!(
            hands.contains("`T: Sync`") && !hands.contains("`T: Send`"),
            "{name}: {hands}"
        );
        let moves = clauses
            .iter()
            .find(|c| c.contains("moves a `T` between threads"))
            .unwrap_or_else(|| panic!("{name}: no clause moves a `T`: {sync}"));
        assert!(
            moves.contains("`T: Send`") && !moves.contains("`T: Sync`"),
            "{name}: {moves}"
        );
        let unbounded = clause(&sync, "`unsafe impl<T> Sync`");
        assert!(
            unbounded.contains("without") && unbounded.contains("unsound"),
            "{name}: {unbounded}"
        );
    }
}

#[test]
fn the_old_wording_of_con_005_is_gone_everywhere_it_is_stated() {
    for (name, text) in con_005_texts() {
        for old in [
            "shared state is synchronized",
            "`unsafe impl Send`/`Sync`",
            "a missing `Send`/`Sync` bound",
        ] {
            assert!(!text.contains(old), "{name} still says {old}: {text}");
        }
        for thread_bound in ["`MutexGuard`", "thread-affine FFI handle", "`RefCell`"] {
            assert!(text.contains(thread_bound), "{name}: {thread_bound}");
        }
    }
}

#[test]
fn an_as_no_from_covers_is_a_correctness_finding_where_it_is_stated() {
    let brief = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/prompts/lens-briefs/rust-maintainability.md");
    let skill = skill_file("rust-review/SKILL.md");
    let prose = skill
        .lines()
        .find(|l| l.starts_with("- **Needless optionality / casts**"))
        .unwrap_or_else(|| panic!("SKILL.md has no MNT-004 checklist line"));
    for (name, text) in [
        (
            "rules.md",
            rows("rust-review/rules.md")["MNT-004"][1].clone(),
        ),
        ("SKILL.md", flat(prose)),
        (
            "rust-maintainability.md",
            flat(&std::fs::read_to_string(&brief).unwrap_or_else(|e| panic!("{e}"))),
        ),
    ] {
        let lossless = text.find("lossless `as` that `From` covers");
        let lossy = text.find("where no `From` impl exists");
        assert!(
            lossless.is_some() && lossy.is_some() && lossless < lossy,
            "{name}: the covered cast is the needless one: {text}"
        );
        let at = lossy.unwrap_or(0);
        let rest = &text[at..];
        let sentence = &rest[..rest.find(['.', ';']).unwrap_or(rest.len())];
        for want in [
            "narrowing",
            "sign-changing",
            "same-width",
            "correctness finding",
            "not",
        ] {
            assert!(sentence.contains(want), "{name}: {want}: {sentence}");
        }
    }
}

#[test]
fn con_005_is_high_for_an_unproven_impl_and_its_cap_is_the_broken_build_alone() {
    let note = footnote("rust-review/rules.md", '⁸');
    assert!(
        note.starts_with(
            "`CON-005` is HIGH for an unproven manual `unsafe impl Send` or `unsafe impl Sync`"
        ),
        "{note}"
    );
    let high = note.find("is HIGH").unwrap_or(usize::MAX);
    let cap = note.find("at most MEDIUM").unwrap_or(0);
    let future = note.find("stopped being").unwrap_or(usize::MAX);
    assert!(
        high < future && future < cap,
        "the cap is the stopped-being-Send case's: {note}"
    );
}

#[test]
fn a_growing_channel_loses_data_only_when_its_messages_have_no_durable_source() {
    let note = footnote("rust-review/rules.md", '⁶');
    let lost = note.find("`data-loss` first").unwrap_or(usize::MAX);
    let outage = note.find("`outage`").unwrap_or(0);
    let clause = &note[lost.min(note.len())..outage.max(lost.min(note.len()))];
    assert!(
        clause.contains("queued") && clause.contains("no durable source"),
        "data-loss is held to messages nothing can send again: {clause}"
    );
}
