use serde_json::{Value, json};

use super::config::problems as config_problems;
use super::floor::{Floor, parse, problems};

mod repo;
mod run;
mod scope;

const MUTATE: [&str; 2] = [
    "integrations/shared/**/*.mjs",
    "!integrations/shared/**/*.test.mjs",
];

fn globs(g: &[&str]) -> Vec<String> {
    g.iter().map(|g| (*g).to_owned()).collect()
}

fn at(score: f64) -> Floor {
    Floor {
        score,
        mutate: globs(&MUTATE),
    }
}

/// The floor committed in this repository.
fn current() -> Floor {
    parse(&std::fs::read_to_string(crate::root().join(super::floor::FILE)).unwrap()).unwrap()
}

#[test]
fn a_floor_lowered_against_the_base_fails_naming_both_values() {
    assert_eq!(
        problems(&at(65.0), Some(&at(70.0))),
        [
            "integrations/shared/mutation-floor.json lowers the mutation floor from 70 to 65 — it may only rise: raise the score instead"
        ]
    );
}

#[test]
fn an_equal_or_a_raised_floor_passes_and_so_does_a_base_without_one() {
    assert!(problems(&at(70.0), Some(&at(70.0))).is_empty());
    assert!(problems(&at(72.5), Some(&at(70.0))).is_empty());
    assert!(problems(&at(70.0), None).is_empty());
}

#[test]
fn a_narrowed_mutate_names_the_glob_dropped_and_the_exclusion_added() {
    let head = Floor {
        score: 70.0,
        mutate: globs(&[
            "integrations/shared/x.mjs",
            "!integrations/shared/**/*.test.mjs",
            "!integrations/shared/y.mjs",
        ]),
    };
    assert_eq!(
        problems(&head, Some(&at(70.0))),
        [
            "integrations/shared/mutation-floor.json drops integrations/shared/**/*.mjs from `mutate` — what the floor is measured over may only widen",
            "integrations/shared/mutation-floor.json adds the exclusion !integrations/shared/y.mjs to `mutate` — what the floor is measured over may only widen"
        ]
    );
}

#[test]
fn a_legacy_head_glob_cannot_replace_a_current_include() {
    let legacy = Floor {
        score: 70.0,
        mutate: globs(&[
            "lib/**/*.mjs",
            "!lib/**/*.test.mjs",
            "!lib/engine-harness.mjs",
            "!lib/sandbox-globals.mjs",
        ]),
    };
    let current = current();
    for include in [
        "integrations/shared/**/*.mjs",
        "integrations/pi/pi-extension.mjs",
    ] {
        let mut head = current.clone();
        for g in &mut head.mutate {
            if g == include {
                "lib/**/*.mjs".clone_into(g);
            }
        }
        for base in [&current, &legacy] {
            assert!(problems(&current, Some(base)).is_empty(), "{base:?}");
            let found = problems(&head, Some(base));
            assert!(
                found
                    .iter()
                    .any(|p| p.contains(&format!("drops {include} from"))),
                "{include}: {found:?}"
            );
        }
    }
}

#[test]
fn config_or_fixtures_coverage_cannot_be_removed_after_widening() {
    for directory in ["config", "fixtures"] {
        let wide = at(70.0);
        let exclusion = format!("!integrations/shared/{directory}/**");
        let mut narrow = wide.clone();
        narrow.mutate.push(exclusion.clone());
        assert!(problems(&wide, Some(&narrow)).is_empty());
        assert!(problems(&narrow, Some(&narrow)).is_empty());
        assert_eq!(
            problems(&narrow, Some(&wide)),
            [format!(
                "integrations/shared/mutation-floor.json adds the exclusion {exclusion} to `mutate` — what the floor is measured over may only widen"
            )]
        );
    }
}

#[test]
fn the_floor_file_is_a_percentage_and_globs_and_nothing_else() {
    for score in [0.0, 70.0, 72.5, 100.0] {
        let text = json!({ "break": score, "mutate": MUTATE }).to_string();
        assert_eq!(parse(&text), Ok(at(score)), "{score}");
    }
    for text in [
        "{}",
        r#"{ "break": 70 }"#,
        r#"{ "break": "70", "mutate": ["a"] }"#,
        r#"{ "break": -1, "mutate": ["a"] }"#,
        r#"{ "break": 101, "mutate": ["a"] }"#,
        r#"{ "break": 100.5, "mutate": ["a"] }"#,
        r#"{ "break": 1e999, "mutate": ["a"] }"#,
        r#"{ "break": null, "mutate": ["a"] }"#,
        r#"{ "break": 70, "mutate": [] }"#,
        r#"{ "break": 70, "mutate": ["!a"] }"#,
        r#"{ "break": 70, "mutate": ["a", ""] }"#,
        r#"{ "break": 70, "mutate": ["a", { "length": 1 }] }"#,
        r#"{ "break": 70, "mutate": ["a", 1] }"#,
        r#"{ "break": 70, "mutate": ["a", "!b", "c"] }"#,
        r#"{ "break": 70, "mutate": ["!b", "a"] }"#,
        r#"{ "break": 70, "mutate": "a" }"#,
        "[70]",
        "not json",
    ] {
        assert_eq!(
            parse(text),
            Err("integrations/shared/mutation-floor.json must be { \"break\": <a percentage, 0 to 100>, \"mutate\": [<a glob to include>, …, <a \"!\" exclusion after them all>, …] }".to_owned()),
            "{text}"
        );
    }
}

#[test]
fn a_config_taking_both_values_from_the_file_passes_and_anything_else_fails() {
    let applies = json!({ "mutate": MUTATE, "break": 70 });
    assert!(config_problems(&applies, &at(70.0)).is_empty());
    for config in [
        json!({}),
        json!({ "mutate": MUTATE }),
        json!({ "break": 70 }),
        json!({ "mutate": MUTATE, "break": 0 }),
        json!({ "mutate": MUTATE, "break": "70" }),
        json!({ "mutate": MUTATE, "break": null }),
        json!({ "mutate": "[function]", "break": 70 }),
    ] {
        assert!(!config_problems(&config, &at(70.0)).is_empty(), "{config}");
    }
    assert_eq!(
        config_problems(
            &json!({ "mutate": ["integrations/shared/x.mjs"], "break": 0 }),
            &at(70.0)
        ),
        [
            "integrations/shared/config/stryker.config.mjs's `mutate` is not integrations/shared/mutation-floor.json's `mutate`",
            "integrations/shared/config/stryker.config.mjs's `thresholds.break` is not integrations/shared/mutation-floor.json's `break`"
        ]
    );
}

#[test]
fn a_config_dropping_files_before_mutate_applies_fails_and_no_or_empty_ignore_patterns_passes() {
    let with = |key: &str, value: Value| {
        let mut c = json!({ "mutate": MUTATE, "break": 70 });
        c[key] = value;
        c
    };
    assert!(config_problems(&with("ignorePatterns", json!([])), &at(70.0)).is_empty());
    for config in [
        with("ignorePatterns", json!(["integrations/shared/weak.mjs"])),
        with("ignorePatterns", json!("integrations/shared")),
        with("ignorePatterns", Value::Null),
        with("files", json!(["integrations/shared/a.mjs"])),
        with("files", Value::Null),
        with("files", json!("[function]")),
    ] {
        assert_eq!(
            config_problems(&config, &at(70.0)),
            [
                "integrations/shared/config/stryker.config.mjs sets `ignorePatterns` or `files`, which drop files before `mutate` applies — integrations/shared/mutation-floor.json declares none"
            ],
            "{config}"
        );
    }
}

#[test]
fn the_committed_floor_is_readable_and_the_committed_stryker_config_applies_it() {
    assert!(current().score > 0.0);
    assert_eq!(super::check(&crate::root(), None), Vec::<String>::new());
}
