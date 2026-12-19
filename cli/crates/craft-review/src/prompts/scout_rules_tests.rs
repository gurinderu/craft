//! What the scout is told the engine adds on its own matches what the plan adds: every profile's
//! always lenses, and `maintainability` in strict mode where the profile offers it.

use crate::content;
use crate::profile::Profile;
use crate::prompts::PromptContext;

/// The clauses of `rules` that say what the engine adds: each text from the last `(`, `.`, `:` or
/// `;` before a "by the engine" up to it.
fn engine_clauses(rules: &str) -> Vec<&str> {
    rules
        .match_indices("by the engine")
        .filter_map(|(at, _)| {
            let before = rules.get(..at)?;
            let from = before.rfind(['(', '.', ':', ';']).map_or(0, |i| i + 1);
            before.get(from..)
        })
        .collect()
}

/// The rest of each sentence that says what the engine adds: from its "by the engine" to the next
/// `.`.
fn engine_sentences(rules: &str) -> Vec<&str> {
    rules
        .match_indices("by the engine")
        .filter_map(|(at, _)| {
            let after = rules.get(at..)?;
            after.get(..after.find('.').unwrap_or(after.len()))
        })
        .collect()
}

/// A lens the engine adds is never one of the scout's choices: each sentence saying the engine
/// adds it tells the scout not to count it, or that its pick does not decide it.
#[test]
fn every_profiles_scout_rules_tell_the_scout_not_to_count_what_the_engine_adds() {
    for p in Profile::all().unwrap() {
        let rules = content::text(&p.scout_rules).unwrap();
        let sentences = engine_sentences(&rules);
        assert!(!sentences.is_empty(), "{}", p.id);
        for s in sentences {
            assert!(
                s.contains("do not count") || s.contains("whatever you pick"),
                "{}: the scout may still count what the engine adds: {s}",
                p.id
            );
        }
    }
}

#[test]
fn every_profiles_scout_rules_say_the_engine_adds_each_of_its_always_lenses() {
    for p in Profile::all().unwrap() {
        let rules = content::text(&p.scout_rules).unwrap();
        let clauses = engine_clauses(&rules);
        for l in &p.always_lenses {
            assert!(
                clauses.iter().any(|c| c.contains(&format!("'{l}'"))),
                "{}: its scout rules do not say the engine adds '{l}': {clauses:?}",
                p.id
            );
        }
    }
}

#[test]
fn the_strict_line_says_the_engine_adds_maintainability_only_where_the_profile_offers_it() {
    let line = content::text("scout-strict").unwrap();
    assert!(
        line.contains("the engine adds 'maintainability' to this review itself"),
        "{line}"
    );
    assert!(
        line.contains("do not count it toward your choices"),
        "{line}"
    );
    let strict = PromptContext {
        strict: true,
        ..PromptContext::fixture("/work/repo", "origin/main")
    };
    for p in Profile::all().unwrap() {
        let prompt = super::scout_prompt(&strict, &p, &[], None).unwrap();
        assert_eq!(
            prompt.contains("STRICT MODE"),
            p.offers("maintainability"),
            "{}",
            p.id
        );
    }
}
