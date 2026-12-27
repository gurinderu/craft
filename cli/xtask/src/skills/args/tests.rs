use super::Args;

fn problems(text: &str) -> Vec<String> {
    Args::new().unwrap().read(text).problems
}

/// The keys each problem names, with its line.
fn flagged(text: &str) -> Vec<(usize, String)> {
    problems(text)
        .iter()
        .map(|p| {
            let (head, _) = p.split_once(':').unwrap();
            let line = head.strip_prefix("line ").unwrap().parse().unwrap();
            let key = p.split('`').nth(1).unwrap().to_owned();
            (line, key)
        })
        .collect()
}

fn one(line: usize, key: &str) -> Vec<(usize, String)> {
    vec![(line, key.to_owned())]
}

#[test]
fn an_object_after_the_engine_workflow_is_held_to_its_keys() {
    let ok = "Run the `craft:review` workflow with\n`{ base: <that commit>, fresh: true, delta: true, fullEvery: 0, depth: 'light', extraLenses: [] }`.";
    assert!(problems(ok).is_empty());
    let bad = "intro\n\nRun the `craft:review` workflow; add\n`{ …, repo: <its absolute path>, intent: <why> }` as usual.";
    assert_eq!(flagged(bad), one(4, "intent"));
    let said = &problems(bad)[0];
    assert!(said.contains("the `craft:review` workflow takes"), "{said}");
    assert!(said.contains("priorDecisions"), "{said}");
}

#[test]
fn values_holding_commas_and_shorthand_keys_are_read_at_the_top_level() {
    let text = "The `craft:review` workflow: `{ optional: ['a', 'b'], path: \"x, y\", pr, files: <a, b> }`";
    assert_eq!(flagged(text), one(1, "files"));
}

#[test]
fn a_span_with_no_key_colon_is_no_object() {
    let text =
        "The `craft:review` workflow: `{0}`, `{:?}`, `{ config, lib }`, `{ type=\"app\"; }`.";
    assert!(problems(text).is_empty());
}

#[test]
fn key_equals_spans_and_the_engine_span_s_own_words_are_read() {
    assert_eq!(
        flagged("Launch the `craft:audit` workflow with `depth=light`."),
        one(1, "depth")
    );
    assert!(problems("the `craft:audit` workflow with `path=` those files").is_empty());
    assert_eq!(
        flagged("and continues with `craft:review run=<dir> intent=x`."),
        one(1, "intent")
    );
    assert_eq!(
        flagged("The `craft:triage-findings` workflow takes `prBase=<sha>` and `fresh=true`."),
        one(1, "fresh")
    );
}

#[test]
fn only_a_named_launch_attributes_and_only_within_its_paragraph() {
    // Followed by "skill", or by nothing that says it is the workflow: no launch.
    assert!(problems("the `craft:review` skill says `{ intent: x }`").is_empty());
    assert!(problems("a `craft:audit` of trunk, `{ intent: x }`").is_empty());
    // Another workflow named later takes the attribution over.
    let other =
        "The `craft:review` workflow, then the `craft:rust-audit` workflow `{ intent: x }`.";
    assert!(problems(other).is_empty());
    // A blank line ends the paragraph.
    assert!(problems("The `craft:review` workflow.\n\n`{ intent: x }`").is_empty());
    // Any other `craft:<id>` later in the paragraph ends the attribution too.
    assert!(
        problems("The `craft:review` workflow; the `craft:memory` skill passes `{ intent: x }`.")
            .is_empty()
    );
    assert!(
        problems("The `craft:review` workflow, then a `craft:audit` of trunk: `intent=x`.")
            .is_empty()
    );
    assert_eq!(
        flagged("A `craft:audit` of trunk, then the `craft:review` workflow: `intent=x`."),
        one(1, "intent")
    );
    // An argument named before the engine is not its argument.
    assert!(problems("`{ intent: x }` and the `craft:review` workflow").is_empty());
}

#[test]
fn an_argument_table_is_held_to_the_engine_named_before_it() {
    let table =
        "| Argument | What it does |\n|---|---|\n| `repo` | x |\n| `_recalled`, `intent` | y |\n";
    let named = format!("The `craft:review` workflow takes these:\n\n{table}");
    assert_eq!(flagged(&named), one(6, "intent"));
    let audit =
        format!("The `craft:audit` workflow's arguments; the `craft:review` skill too:\n\n{table}");
    assert_eq!(flagged(&audit), one(6, "intent"));
    assert!(problems(&format!("No launch named here.\n\n{table}")).is_empty());
}

#[test]
fn bare_names_listed_after_add_or_pass_are_read() {
    // The wording #945 was written in.
    let text = "In Claude Code run the\n`craft:review` workflow, ... which is a delta round already. Add `repo` and `intent` as usual.";
    assert_eq!(flagged(text), one(2, "intent"));
    assert_eq!(
        flagged("The `craft:audit` workflow: pass `path`, `batchBytes` or `depth`."),
        one(1, "depth")
    );
    // A serial comma, and a list wrapped across lines in a later paragraph.
    assert_eq!(
        flagged("The `craft:review` workflow: add `repo`, `base`, and `intent`."),
        one(1, "intent")
    );
    assert_eq!(
        flagged("x\n\nThe `craft:review` workflow; pass `repo`, `base`,\nor `intent` too."),
        one(4, "intent")
    );
    // Not a bare name, or not listed after the verb: not read.
    assert!(
        problems("The `craft:review` workflow: add `git diff`, `--intent` and `a.b`.").is_empty()
    );
    assert!(problems("The `craft:review` workflow reads `intent` and `true`.").is_empty());
}

#[test]
fn a_listed_run_ends_where_its_separators_end() {
    // A span past a word that is no separator is not listed.
    assert!(
        problems("The `craft:review` workflow: add `repo`, then name `intent` in the brief.")
            .is_empty()
    );
    assert!(
        problems("The `craft:review` workflow: pass `repo` and read `intent` after it.").is_empty()
    );
    // Within the run, each listed name is read up to its last.
    assert_eq!(
        flagged("The `craft:review` workflow: add `repo` and `intent`, then name `other`."),
        one(1, "intent")
    );
}

#[test]
fn add_or_pass_is_read_only_as_a_word_of_its_own() {
    for verb in ["bypass", "compass", "readd", "Bypass"] {
        let found = problems(&format!("The `craft:review` workflow: {verb} `intent`."));
        assert!(found.is_empty(), "{verb}: {found:?}");
    }
    assert_eq!(
        flagged("The `craft:review` workflow, then Pass `intent`."),
        one(1, "intent")
    );
}

#[test]
fn a_bare_name_opens_with_a_letter_or_an_underscore() {
    // `_recalled` is taken; another name with a leading underscore is read and held to the keys.
    assert_eq!(
        flagged("The `craft:review` workflow: add `_recalled` and `_bogus`."),
        one(1, "_bogus")
    );
    // A span opening with a digit or a sign is no bare name: not read.
    assert!(problems("The `craft:review` workflow: add `1x`, `-x` or `+x`.").is_empty());
}

#[test]
fn a_launch_under_any_of_craft_s_prefixes_is_held_and_another_plugin_s_is_not() {
    for prefix in ["craft", "craft-review", "craft-developer"] {
        let name = format!("{prefix}:review");
        for text in [
            format!("Run the `{name}` workflow with `{{ base: x, intent: y }}`."),
            format!("Run the `{name}` workflow; add `repo` and `intent`."),
            format!("Continue with `{name} run=<dir> intent=x`."),
            format!(
                "The `{name}` workflow:\n\n| Argument | What it does |\n|---|---|\n| `intent` | x |\n"
            ),
        ] {
            let said = problems(&text);
            assert_eq!(said.len(), 1, "{text}: {said:?}");
            assert!(
                said[0].contains(&format!("the `{name}` workflow takes")),
                "{said:?}"
            );
        }
        // Another of craft's names ends the attribution, whatever its prefix.
        let other =
            format!("The `craft:review` workflow; the `{prefix}:memory` skill: `intent=x`.");
        assert!(problems(&other).is_empty(), "{other}");
    }
    assert!(problems("Run the `other:review` workflow with `intent=x`.").is_empty());
}
