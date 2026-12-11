//! CON-005, MNT-004 and the footnotes that cap them, read by what each clause says, not by the
//! words it holds: each claim is held by its affirmative phrase, matched as whole words, in a
//! clause that carries no word turning it around — an unbounded impl is the unsound case, each
//! `Sync` bound goes with its own sharing, an `as` no `From` covers is a correctness finding, and
//! the old wording is gone (realm @nick/craft, node #931).

#![expect(
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    reason = "the helpers are steps of the tests, failing loudly like them; each slice starts and \
              ends at a match of ASCII text"
)]

mod common;

use common::catalogue::{flat, footnote, rows, send_and_sync, skill_file};

/// The words that turn a claim around.
const NEGATORS: [&str; 10] = [
    "not", "no", "never", "nor", "none", "neither", "except", "cannot", "unless", "nothing",
];

/// Where `phrase` stands in `text` as whole words: no letter or digit just before or after it.
fn word_at(text: &str, phrase: &str) -> Option<usize> {
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(phrase).map(|(at, _)| at).find(|&at| {
        !word(text[..at].chars().next_back()) && !word(text[at + phrase.len()..].chars().next())
    })
}

/// Whether `text` holds `phrase` as whole words.
fn says(text: &str, phrase: &str) -> bool {
    word_at(text, phrase).is_some()
}

/// The first word of `span` that turns a claim around, if any.
fn negated(span: &str) -> Option<&'static str> {
    // The ASCII apostrophe and the typographic one (U+2019).
    for fused in ["n't", "n\u{2019}t"] {
        if span.contains(fused) {
            return Some(fused);
        }
    }
    NEGATORS.into_iter().find(|n| says(span, n))
}

/// `span` holds one of `phrases` as whole words and nothing that turns it around.
fn affirms(name: &str, span: &str, phrases: &[&str]) {
    assert!(
        phrases.iter().any(|p| says(span, p)),
        "{name}: none of {phrases:?} in: {span}"
    );
    assert_eq!(negated(span), None, "{name}: turned around: {span}");
}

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

/// The segment of `text` holding `marker`, between the nearest `,`, `;` or `—` on either side.
fn segment<'a>(text: &'a str, marker: &str) -> &'a str {
    let at = text
        .find(marker)
        .unwrap_or_else(|| panic!("no {marker}: {text}"));
    let start = text[..at]
        .char_indices()
        .rfind(|&(_, c)| matches!(c, ',' | ';' | '—'))
        .map_or(0, |(s, c)| s + c.len_utf8());
    let end = text[at..]
        .find([',', ';', '—'])
        .map_or(text.len(), |e| at + e);
    &text[start..end]
}

/// `text` from its start through the end of `phrase`, which it must hold.
fn through<'a>(name: &str, text: &'a str, phrase: &str) -> &'a str {
    let at = text
        .find(phrase)
        .unwrap_or_else(|| panic!("{name}: no {phrase}: {text}"));
    &text[..at + phrase.len()]
}

#[test]
fn an_unbounded_send_impl_is_named_unsound_and_the_bounded_one_sound() {
    for (name, text) in con_005_texts() {
        let (send, _) = send_and_sync(&text);
        let unbounded = clause(&send, "`unsafe impl<T> Send`");
        assert!(says(unbounded, "without"), "{name}: {unbounded}");
        affirms(name, unbounded, &["is unsound"]);
        let owned = &send[send
            .find("uniquely owns")
            .unwrap_or_else(|| panic!("{name}: no uniquely owned pointer: {send}"))..];
        let owned = &owned[..owned.find("`unsafe impl<T> Send`").unwrap_or(owned.len())];
        affirms(name, owned, &["is sound only"]);
        assert!(says(owned, "bounded `T: Send`"), "{name}: {owned}");
        for wrong in ["unsound", "without"] {
            assert!(!says(owned, wrong), "{name}: {wrong}: {owned}");
        }
    }
}

#[test]
fn each_sync_bound_goes_with_its_own_sharing() {
    for (name, text) in con_005_texts() {
        let (_, sync) = send_and_sync(&text);
        let hands = segment(&sync, "hands out `&T`");
        affirms(
            name,
            hands,
            &[
                "hands out `&T` needs `T: Sync`",
                "`T: Sync` for a wrapper that hands out `&T`",
            ],
        );
        assert!(!hands.contains("`T: Send`"), "{name}: {hands}");
        let moves = segment(&sync, "moves a `T` between threads");
        affirms(
            name,
            moves,
            &[
                "moves a `T` between threads through `&self` (as `Mutex` does) needs `T: Send`",
                "`T: Send` for one that moves a `T` between threads through `&self`",
            ],
        );
        assert!(!moves.contains("`T: Sync`"), "{name}: {moves}");
        let unbounded = clause(&sync, "`unsafe impl<T> Sync`");
        assert!(says(unbounded, "without"), "{name}: {unbounded}");
        affirms(name, unbounded, &["is unsound"]);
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
        // The thread-bound fields make a Send impl unsound, the unsynchronised cells a Sync one:
        // each list follows its impl straight on, as the catalogue's verdict (`unsound when`) or as
        // a case of the checklist's and the brief's list of unproven impls, nothing between.
        let (send, sync) = send_and_sync(&text);
        let tied =
            "tied to the thread that made it (`Rc`, a `MutexGuard`, a thread-affine FFI handle)";
        let field = through(name, &send, tied);
        let verdict = &field[..field.len() - tied.len()];
        assert!(
            [
                " moves the value to another thread: unsound when a field is ",
                " with a field ",
            ]
            .contains(&verdict),
            "{name}: {verdict}"
        );
        let cells =
            "with no synchronization (`Cell`, `RefCell`, a raw pointer written through `&self`)";
        let before = through(name, &sync, cells);
        let mutation = &before[..before.len() - cells.len()];
        assert!(
            [
                " shares `&T` across threads: unsound when the type mutates through `&self` ",
                " over mutation through `&self` ",
            ]
            .contains(&mutation),
            "{name}: {mutation}"
        );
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
        let lossless = text
            .find("lossless `as` that `From` covers")
            .unwrap_or_else(|| panic!("{name}: no lossless cast: {text}"));
        let lossy = text
            .find("where no `From` impl exists")
            .unwrap_or_else(|| panic!("{name}: no lossy cast: {text}"));
        assert!(lossless < lossy, "{name}: {text}");
        // The covered cast is the needless one: `From` belongs there.
        let covered = &text[lossless..lossy];
        let covered = &covered[..covered.find(['—', ';']).unwrap_or(covered.len())];
        affirms(name, covered, &["where `From` belongs"]);
        let rest = &text[lossy + "where no `From` impl exists".len()..];
        let sentence = &rest[..rest.find(['.', ';']).unwrap_or(rest.len())];
        // Its kinds, none of them taken back.
        let kinds = through(name, sentence, "same-width");
        affirms(name, kinds, &["narrowing"]);
        assert!(says(kinds, "sign-changing"), "{name}: {kinds}");
        // Only where the code reaches a value the cast changes.
        assert!(
            says(sentence, "when the code reaches a value it changes"),
            "{name}: the condition is not said as `when`: {sentence}"
        );
        // Not the maintainability rule...
        assert!(
            [
                "is **not** this rule",
                "is not maintainability",
                "not a maintainability remark"
            ]
            .iter()
            .any(|d| says(sentence, d)),
            "{name}: it is not said to leave maintainability: {sentence}"
        );
        // ...but a correctness finding, in a clause that does not take it back.
        let at = word_at(sentence, "correctness finding")
            .unwrap_or_else(|| panic!("{name}: no correctness finding: {sentence}"));
        let from = sentence[..at]
            .char_indices()
            .rfind(|&(_, c)| matches!(c, ':' | '—' | ','))
            .map_or(0, |(s, c)| s + c.len_utf8());
        let end = at + "correctness finding".len();
        let to = sentence[end..]
            .find([':', '—', ','])
            .map_or(sentence.len(), |e| end + e);
        let finding = &sentence[from..end];
        // Neither before the phrase nor after it within its clause is it taken back.
        assert_eq!(
            negated(&sentence[end..to]),
            None,
            "{name}: taken back after the finding: {}",
            &sentence[from..to]
        );
        affirms(
            name,
            finding,
            &[
                "report it as a correctness finding",
                "it is a correctness finding",
                "is a correctness finding",
            ],
        );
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
    let first = &note[..note.find(':').unwrap_or(note.len())];
    assert_eq!(negated(first), None, "{first}");
    let future = "stopped being `Send`/`Sync` corrupts nothing";
    let at = note
        .find(future)
        .unwrap_or_else(|| panic!("no {future}: {note}"));
    let cap = note[at..]
        .find("at most MEDIUM")
        .unwrap_or_else(|| panic!("the cap is not the stopped-being-Send case's: {note}"));
    let span = &note[at + future.len()..at + cap];
    assert_eq!(negated(span), None, "the cap is taken back: {span}");
}

#[test]
fn a_growing_channel_loses_data_only_when_its_messages_have_no_durable_source() {
    let note = footnote("rust-review/rules.md", '⁶');
    let lost = "`data-loss` first when the killed process takes its queued messages with it and \
                they have no durable source to be sent again from;";
    assert!(
        note.contains(lost),
        "data-loss is held to messages nothing can send again: {note}"
    );
}
