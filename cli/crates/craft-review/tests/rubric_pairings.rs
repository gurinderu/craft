//! CON-005, MNT-004 and the footnotes that cap them, in the three places each is stated (the
//! catalogue `rules.md`, the checklist `SKILL.md`, the lens's brief), held to what they say
//! (realm @nick/craft, node #931). What is checked, and nothing more:
//!
//! - each claim by its affirmative phrase, one of the forms listed beside it, matched as whole
//!   words (no letter or digit just before or after it);
//! - its pairing: the phrase names the case with the verdict that case takes (an unbounded impl
//!   is unsound, `T: Sync` goes with handing out `&T` and `T: Send` with moving a `T`, a list of
//!   thread-bound fields or unsynchronised cells follows its impl after one of the listed
//!   openings), and the other pairing's bound is absent from the clause;
//! - no negator from [`NEGATORS`], nor a fused `n't`/`n’t`, within the span each test reads for
//!   the claim — its clause, cut where that test says (at a `.`, `;`, `)`, `:`, `—` or `,`, or
//!   at the next phrase it pins); after MNT-004's correctness finding the span runs on to the
//!   next `.`, `;`, `:` or `—`, commas included, the paired denial `not a maintainability remark`,
//!   as whole words, the one `not` allowed there;
//! - no negator in the clause leading into CON-005's first `unsafe impl Send` and first `unsafe
//!   impl Sync`, nor into footnote ⁶'s data loss (from the `.`, `;`, `:`, `—`, `,` or `)` before
//!   it);
//! - each named condition in the same sentence as its claim and governing it: MNT-004's "when the
//!   code reaches a value it changes" right after the correctness finding, or closing the clause
//!   that leads into it (only spaces before that clause's `,`, `:` or `—`), with no negator before
//!   it in its own clause but the denial of maintainability; CON-002's data loss and CON-005's cap
//!   held by their whole phrase;
//! - the retired wording, absent.
//!
//! A rewording outside those forms is not caught: a negation by a word not in [`NEGATORS`], a
//! claim moved into another clause in words these forms still match, or a meaning carried by
//! words no check reads. The checks hold today's texts to their forms; they do not read prose.

#![expect(
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    reason = "the helpers are steps of the tests, failing loudly like them; every slice index is a \
              char boundary — the start or end of a `str` match, a `char` pattern's match, or a \
              `char_indices` position"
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

/// The first word of `span` that turns a claim around, if any, whatever its case: a sentence or a
/// clause may open with one ("Never …", "No …").
fn negated(span: &str) -> Option<&'static str> {
    let span = span.to_lowercase();
    // The ASCII apostrophe and the typographic one (U+2019).
    for fused in ["n't", "n\u{2019}t"] {
        if span.contains(fused) {
            return Some(fused);
        }
    }
    NEGATORS.into_iter().find(|n| says(&span, n))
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

/// The clause of `text` that leads into `phrase`, which it must hold: from the last `.`, `;`, `:`,
/// `—`, `,` or `)` before it up to it.
fn leading<'a>(name: &str, text: &'a str, phrase: &str) -> &'a str {
    let at = text
        .find(phrase)
        .unwrap_or_else(|| panic!("{name}: no {phrase}: {text}"));
    let from = text[..at]
        .char_indices()
        .rfind(|&(_, c)| matches!(c, '.' | ';' | ':' | '—' | ',' | ')'))
        .map_or(0, |(s, c)| s + c.len_utf8());
    &text[from..at]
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
        // Nothing turns either impl around before it is named: each is a case the rule takes.
        for imp in ["`unsafe impl Send`", "`unsafe impl Sync`"] {
            let lead = leading(name, &text, imp);
            assert_eq!(negated(lead), None, "{name}: {imp} turned around: {lead}");
        }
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

/// MNT-004's condition: only where the code reaches a value the cast changes.
const CONDITION: &str = "when the code reaches a value it changes";

/// `text` with each whole-word `denial` of maintainability cut out: the one `not` each may say.
fn without(text: &str, denials: &[&str]) -> String {
    let mut out = text.to_owned();
    for d in denials {
        while let Some(at) = word_at(&out, d) {
            out.replace_range(at..at + d.len(), "");
        }
    }
    out
}

/// Where MNT-004's correctness finding stands in a sentence already cut at `.` and `;`.
struct Finding {
    /// The start of its clause: past the `:`, `—` or `,` before it, or the sentence's start.
    from: usize,
    /// Where that boundary starts, when there is one.
    bound: Option<usize>,
    /// The end of the phrase `correctness finding`.
    end: usize,
    /// The end of its clause after it, at the next `:` or `—`, commas included.
    to: usize,
}

impl Finding {
    /// The finding whose phrase starts at `at` in `sentence`.
    fn at(sentence: &str, at: usize) -> Self {
        let bound = sentence[..at]
            .char_indices()
            .rfind(|&(_, c)| matches!(c, ':' | '—' | ','));
        let end = at + "correctness finding".len();
        let to = sentence[end..]
            .find([':', '—'])
            .map_or(sentence.len(), |e| end + e);
        Self {
            from: bound.map_or(0, |(s, c)| s + c.len_utf8()),
            bound: bound.map(|(s, _)| s),
            end,
            to,
        }
    }

    /// The word after the phrase that takes it back, the paired denial of maintainability, as
    /// whole words, the one `not` allowed there.
    fn taken_back(&self, sentence: &str) -> Option<&'static str> {
        negated(&without(
            &sentence[self.end..self.to],
            &["not a maintainability remark"],
        ))
    }

    /// The condition governs the finding: right after it, or closing the clause that leads into
    /// it, only spaces before that clause's boundary — and the clause the condition closes says no
    /// negator before it but the denial of maintainability ("except when …" would turn it around).
    fn governed(&self, sentence: &str) -> bool {
        let Some(cond) = word_at(sentence, CONDITION) else {
            return false;
        };
        if cond == self.end + 1 {
            return true;
        }
        let Some(bound) = self.bound else {
            return false;
        };
        let closes = cond + CONDITION.len() <= bound
            && sentence[cond + CONDITION.len()..bound].trim().is_empty();
        let lead = sentence[..cond]
            .char_indices()
            .rfind(|&(_, c)| matches!(c, ':' | '—' | ',' | ';'))
            .map_or(0, |(s, c)| s + c.len_utf8());
        let into = without(
            &sentence[lead..cond],
            &["is **not** this rule", "is not maintainability"],
        );
        closes && negated(&into).is_none()
    }
}

/// The finding of `sentence`, which holds the phrase.
fn finding_of(sentence: &str) -> Finding {
    let at = word_at(sentence, "correctness finding")
        .unwrap_or_else(|| panic!("no correctness finding: {sentence}"));
    Finding::at(sentence, at)
}

#[test]
fn the_finding_s_clause_runs_past_commas_to_a_colon_or_a_dash_and_keeps_its_one_denial() {
    let taken = |s: &str| finding_of(s).taken_back(s);
    // Past a comma the clause goes on: a negator there takes the finding back.
    assert_eq!(
        taken("it is a correctness finding, never mind the cast"),
        Some("never")
    );
    assert_eq!(
        taken("it is a correctness finding, rated by its harm"),
        None
    );
    // A colon or a dash ends it.
    assert_eq!(taken("it is a correctness finding: not a style note"), None);
    assert_eq!(
        taken("it is a correctness finding — not a style note"),
        None
    );
    // The paired denial is allowed as whole words only.
    assert_eq!(
        taken("it is a correctness finding, not a maintainability remark"),
        None
    );
    assert_eq!(
        taken("it is a correctness finding, cannot a maintainability remark"),
        Some("cannot")
    );
    assert_eq!(
        taken("it is a correctness finding, not a maintainability remarks"),
        Some("not")
    );
}

#[test]
fn the_condition_governs_the_finding_only_beside_it_and_never_turned_around() {
    let governed = |s: &str| finding_of(s).governed(s);
    // Right after the finding, or closing the clause that leads into it, at a `,`, `:` or `—`.
    assert!(governed(
        "it is a correctness finding when the code reaches a value it changes"
    ));
    assert!(governed(
        "when the code reaches a value it changes, it is a correctness finding"
    ));
    assert!(governed(
        "when the code reaches a value it changes — it is a correctness finding"
    ));
    assert!(governed(
        "is **not** this rule when the code reaches a value it changes: report it as a correctness finding"
    ));
    // Elsewhere in the sentence, or turned around in the clause it closes: not.
    assert!(!governed(
        "it is a correctness finding, rated by its harm when the code reaches a value it changes"
    ));
    assert!(!governed(
        "when the code reaches a value it changes, as noted: it is a correctness finding"
    ));
    assert!(!governed(
        "except when the code reaches a value it changes, it is a correctness finding"
    ));
    assert!(!governed(
        "never when the code reaches a value it changes — it is a correctness finding"
    ));
    assert!(!governed("it is a correctness finding"));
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
        // ...but a correctness finding, in a clause that does not take it back, governed by its
        // condition.
        let at = word_at(sentence, "correctness finding")
            .unwrap_or_else(|| panic!("{name}: no correctness finding: {sentence}"));
        let span = Finding::at(sentence, at);
        assert_eq!(
            span.taken_back(sentence),
            None,
            "{name}: taken back after the finding: {}",
            &sentence[span.from..span.to]
        );
        assert!(
            span.governed(sentence),
            "{name}: the condition does not govern the correctness finding: {sentence}"
        );
        let finding = &sentence[span.from..span.end];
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
    // Nothing before it in its clause turns it around.
    let lead = leading("footnote ⁶", &note, lost);
    assert_eq!(negated(lead), None, "data-loss turned around: {lead}");
}

#[test]
fn the_clause_leading_into_a_phrase_runs_from_the_boundary_before_it() {
    assert_eq!(leading("t", "a, never `x` here", "`x`"), " never ");
    assert_eq!(leading("t", "a (b) c `x`", "`x`"), " c ");
    assert_eq!(leading("t", "`x` first", "`x`"), "");
}

#[test]
fn a_fused_negator_is_caught_with_either_apostrophe_and_a_word_holding_one_is_not() {
    assert_eq!(
        negated("what it points to can\u{2019}t be sent"),
        Some("n\u{2019}t")
    );
    assert_eq!(negated("what it points to can't be sent"), Some("n't"));
    assert_eq!(negated("a notable cast, a nonce"), None, "whole words only");
    assert_eq!(negated("it changes nothing"), Some("nothing"));
    assert_eq!(negated("is a correctness finding"), None);
}

#[test]
fn a_capitalised_negator_opening_a_clause_is_caught() {
    assert_eq!(
        negated(" Never a manual `unsafe impl Send` "),
        Some("never")
    );
    assert_eq!(negated("No manual "), Some("no"));
    assert_eq!(negated("It CAN'T be sent"), Some("n't"));
    assert_eq!(negated("Notable, a Nonce"), None, "whole words only");
}
