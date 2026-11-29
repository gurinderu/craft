//! The form gate over both tables. What JavaScript let a hand slip write — a group or entry as a bare string, `null`,
//! a number or an array, a phrase that is no string, a reason that is `0`, `false`, an array or an object — the
//! tables' types refuse at compile time; what is left to refuse at run time is held here.

use super::super::agents::Agents;
use super::super::form::{Spec, table_form_problems};
use super::super::tables::{Exemptions, Group, OUTCOMES, Registry};
use super::{TWO_GROUPS, VERDICT_RUBRIC, content, pair};

fn via_registry(group: Group<'_>) -> Vec<String> {
    let (root, port) = pair();
    content(
        &root,
        &port,
        &[("verdict", OUTCOMES), ("evidence", group)],
        &[],
    )
}

fn via_exemptions(exemptions: Exemptions<'_>) -> Vec<String> {
    let (root, port) = pair();
    content(&root, &port, TWO_GROUPS, exemptions)
}

#[test]
fn a_group_with_no_key_or_a_phrase_list_saying_nothing_is_a_form_problem_naming_group_and_key() {
    let groups: [Group<'_>; 5] = [
        &[],
        &[("evidence", &[])],
        &[("evidence", &["Evidence of work", ""])],
        &[("evidence", &[" "])],
        &[("evidence", &["\t"])],
    ];
    for group in groups {
        let problems = via_registry(group);
        assert!(
            !problems.is_empty()
                && problems
                    .iter()
                    .all(|p| p.contains("REQUIREMENTS group \"evidence\"")),
            "{group:?}: {problems:?}"
        );
    }
    let keyed = via_registry(&[("evidence", &[])]);
    assert_eq!(
        keyed,
        [
            "REQUIREMENTS group \"evidence\", key \"evidence\" must list its phrases as a non-empty array of non-blank strings — a bare string is matched per character, and an empty or whitespace-only phrase reads as reachable in almost any prose"
        ]
    );
}

#[test]
fn an_empty_exemption_entry_or_a_blank_reason_is_a_form_problem_naming_entry_and_group() {
    let empty = via_exemptions(&[("rust-reviewer", &[])]);
    assert_eq!(
        empty,
        [
            "REQUIREMENT_EXEMPTIONS entry \"rust-reviewer\" is not a non-empty object mapping group names to reasons — the entry can excuse nothing and cannot be swept; fix or drop it"
        ]
    );
    for reason in ["", "   ", "\u{3000}"] {
        let problems = via_exemptions(&[("rust-reviewer", &[("evidence", reason)])]);
        assert!(
            problems.iter().any(|p| p
                .contains("REQUIREMENT_EXEMPTIONS entry \"rust-reviewer\", group \"evidence\"")),
            "{reason:?}: {problems:?}"
        );
    }
}

#[test]
fn the_same_empty_record_reds_both_tables() {
    assert!(
        via_registry(&[])
            .iter()
            .any(|p| p.contains("REQUIREMENTS group \"evidence\""))
    );
    assert!(
        via_exemptions(&[("rust-reviewer", &[])])
            .iter()
            .any(|p| p.contains("REQUIREMENT_EXEMPTIONS entry \"rust-reviewer\""))
    );
}

#[test]
fn a_name_written_twice_is_a_form_problem_since_only_the_first_is_consulted() {
    let twice: Registry<'_> = &[("verdict", OUTCOMES), ("verdict", OUTCOMES)];
    let (root, port) = pair();
    assert_eq!(
        content(&root, &port, twice, &[]),
        ["REQUIREMENTS group \"verdict\" is named twice — only the first is consulted; merge them"]
    );
    let keys = via_registry(&[("a", &["x"]), ("a", &["y"])]);
    assert_eq!(
        keys,
        [
            "REQUIREMENTS group \"evidence\", key \"a\" is named twice — only the first is consulted; merge them"
        ]
    );
    let entries = via_exemptions(&[
        ("rust-reviewer", &[("evidence", "r")]),
        ("rust-reviewer", &[("evidence", "r")]),
    ]);
    assert_eq!(
        entries,
        [
            "REQUIREMENT_EXEMPTIONS entry \"rust-reviewer\" is named twice — only the first is consulted; merge them"
        ]
    );
}

#[test]
fn an_empty_registry_is_a_form_problem_not_a_vacuous_green() {
    let root = Agents::from([("rust-reviewer", VERDICT_RUBRIC)]);
    let port = Agents::from([("rust-reviewer", "No verdict words anywhere in this port.")]);
    assert_eq!(
        content(&root, &port, &[], &[]),
        [
            "REQUIREMENTS carries no groups — the gate would compare nothing; register at least one group"
        ]
    );
}

#[test]
fn one_gate_carries_the_invariant_for_any_table_of_the_shape() {
    let spec = Spec {
        surface: "SOME_FUTURE_TABLE",
        entry_noun: "entry",
        key_noun: "key",
        entry_rule: "is not a non-empty object — fix it",
        leaf_rule: "must be the string \"valid\"",
    };
    let ok = |v: &&str| *v == "valid";
    assert!(table_form_problems(&[("good", &[("k", "valid")])], &spec, ok).is_empty());
    assert_eq!(
        table_form_problems(&[("broken", &[])], &spec, ok),
        ["SOME_FUTURE_TABLE entry \"broken\" is not a non-empty object — fix it"]
    );
    let half: &[(&str, &[(&str, &str)])] = &[("half", &[("k", "valid"), ("j", "junk")])];
    assert_eq!(
        table_form_problems(half, &spec, ok),
        ["SOME_FUTURE_TABLE entry \"half\", key \"j\" must be the string \"valid\""]
    );
}
