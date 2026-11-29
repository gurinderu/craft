//! Whether the Stryker config applies the floor, judged on the values the shim prints.

use serde_json::{Value, json};

use super::super::config::problems as config_problems;
use super::{MUTATE, at};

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
