//! The form gate over the hand-authored tables: one gate for every table of the shape entry → (key → leaf), so a
//! slip that would gate or excuse nothing is a loud problem naming the table and the entry. The type already refuses
//! a record that is not a map and a leaf of the wrong type; what it cannot refuse is an empty record, a leaf that
//! says nothing, and a name written twice, whose second entry nothing would ever consult.

use std::collections::BTreeSet;

use super::tables::{Exemptions, Registry};
use crate::js;

/// How a table's problems name it.
pub struct Spec<'s> {
    pub surface: &'s str,
    pub entry_noun: &'s str,
    pub key_noun: &'s str,
    pub entry_rule: &'s str,
    pub leaf_rule: &'s str,
}

/// Each malformed entry and leaf of `table`, in its order.
pub fn table_form_problems<L>(
    table: &[(&str, &[(&str, L)])],
    spec: &Spec<'_>,
    leaf_ok: impl Fn(&L) -> bool,
) -> Vec<String> {
    let Spec {
        surface,
        entry_noun,
        key_noun,
        ..
    } = spec;
    let mut problems = Vec::new();
    let mut entries = BTreeSet::new();
    for (name, record) in table {
        if !entries.insert(*name) {
            problems.push(format!("{surface} {entry_noun} \"{name}\" is named twice — only the first is consulted; merge them"));
            continue;
        }
        if record.is_empty() {
            problems.push(format!(
                "{surface} {entry_noun} \"{name}\" {}",
                spec.entry_rule
            ));
            continue;
        }
        let mut keys = BTreeSet::new();
        for (key, leaf) in *record {
            if !keys.insert(*key) {
                problems.push(format!("{surface} {entry_noun} \"{name}\", {key_noun} \"{key}\" is named twice — only the first is consulted; merge them"));
            } else if !leaf_ok(leaf) {
                problems.push(format!(
                    "{surface} {entry_noun} \"{name}\", {key_noun} \"{key}\" {}",
                    spec.leaf_rule
                ));
            }
        }
    }
    problems
}

fn blank(s: &str) -> bool {
    js::trim(s).is_empty()
}

/// Each group a record of key → non-empty list of non-blank phrases, and the registry non-empty: with no group the
/// check compares nothing.
pub fn requirements_form_problems(requirements: Registry<'_>) -> Vec<String> {
    let spec = Spec {
        surface: "REQUIREMENTS",
        entry_noun: "group",
        key_noun: "key",
        entry_rule: "is not a non-empty object mapping requirement keys to phrase arrays — the group can gate nothing; fix the registry",
        leaf_rule: "must list its phrases as a non-empty array of non-blank strings — a bare string is matched per character, and an empty or whitespace-only phrase reads as reachable in almost any prose",
    };
    let ok = |phrases: &&[&str]| !phrases.is_empty() && !phrases.iter().any(|p| blank(p));
    let mut problems = table_form_problems(requirements, &spec, ok);
    if requirements.is_empty() {
        problems.push(
            "REQUIREMENTS carries no groups — the gate would compare nothing; register at least one group"
                .to_owned(),
        );
    }
    problems
}

/// Each exemption a record of group → non-blank reason; empty is the table's healthy state.
pub fn exemptions_form_problems(exemptions: Exemptions<'_>) -> Vec<String> {
    let spec = Spec {
        surface: "REQUIREMENT_EXEMPTIONS",
        entry_noun: "entry",
        key_noun: "group",
        entry_rule: "is not a non-empty object mapping group names to reasons — the entry can excuse nothing and cannot be swept; fix or drop it",
        leaf_rule: "must carry its reason as a non-empty string — an entry is a REASON, not a silence",
    };
    table_form_problems(exemptions, &spec, |reason: &&str| !blank(reason))
}
