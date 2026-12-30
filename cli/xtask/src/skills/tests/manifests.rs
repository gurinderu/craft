use serde_json::{Value, json};

use super::super::MANIFEST;
use super::super::manifests::{CODEX, MARKETPLACES, problems};
use crate::plugins::MARKETPLACE;

#[test]
fn both_marketplaces_carry_the_name_an_install_command_is_read_by() {
    for rel in MARKETPLACES {
        let src = std::fs::read_to_string(crate::root().join(rel)).unwrap();
        let doc: Value = serde_json::from_str(&src).unwrap();
        assert_eq!(doc["name"], MARKETPLACE, "{rel}");
    }
}

#[test]
fn malformed_json_is_reported_for_every_manifest() {
    for rel in [CODEX].into_iter().chain(MARKETPLACES) {
        for src in ["", "{"] {
            let got = problems(rel, src, "craft");
            assert_eq!(got.len(), 1);
            assert!(got[0].starts_with("not JSON: "), "{rel}: {got:?}");
        }
    }
}

#[test]
fn absent_empty_or_non_string_names_do_not_count_as_the_plugin() {
    for rel in [CODEX].into_iter().chain(MARKETPLACES) {
        for src in [
            "null",
            "[]",
            "{}",
            r#"{"name": 1}"#,
            r#"{"name": ""}"#,
            r#"{"name": "craft", "plugins": {}}"#,
            r#"{"plugins": []}"#,
            r#"{"plugins": [{}]}"#,
            r#"{"plugins": [{"name": null}]}"#,
            r#"{"plugins": [{"name": 1}]}"#,
            r#"{"plugins": [{"name": ""}]}"#,
        ] {
            if rel == CODEX && src.contains(r#""name": "craft""#) {
                continue;
            }
            assert_eq!(
                problems(rel, src, "craft"),
                [format!(
                    "does not name the plugin `craft`, which {MANIFEST} ships"
                )],
                "{rel}: {src}"
            );
        }
    }
}

#[test]
fn an_invalid_primary_name_is_left_to_the_inventory_check() {
    for rel in [CODEX].into_iter().chain(MARKETPLACES) {
        for shipped in ["", "crafted"] {
            assert!(problems(rel, "{}", shipped).is_empty());
        }
    }
}

fn source(rel: &str) -> Value {
    if rel == MARKETPLACES[0] {
        json!({
            "source": "url",
            "url": "https://github.com/gurinderu/craft.git",
            "ref": "claude-code-plugin"
        })
    } else {
        json!({"source": "local", "path": "."})
    }
}

#[test]
fn each_source_identity_field_selects_the_delivery_independently_of_its_name() {
    for rel in MARKETPLACES {
        let original = source(rel);
        let valid = json!({"plugins": [{"name": "craft", "source": original}]});
        assert!(problems(rel, &valid.to_string(), "craft").is_empty());
        for field in original.as_object().unwrap().keys() {
            for value in [Value::Null, json!(1), json!(""), json!("unrelated")] {
                let mut changed = original.clone();
                changed[field] = value;
                let doc = json!({"plugins": [{"name": "craft", "source": changed}]});
                assert!(
                    !problems(rel, &doc.to_string(), "craft").is_empty(),
                    "{rel}: {doc}"
                );
            }
        }
    }
}

#[test]
fn the_selected_delivery_requires_its_own_nonempty_string_name() {
    for rel in MARKETPLACES {
        for name in [Value::Null, json!(1), json!(""), json!("crafted")] {
            let doc = json!({"plugins": [{"name": name, "source": source(rel)}]});
            assert!(!problems(rel, &doc.to_string(), "craft").is_empty());
        }
        let doc = json!({"plugins": [{"source": source(rel)}]});
        assert!(!problems(rel, &doc.to_string(), "craft").is_empty());
    }
}

#[test]
fn another_entry_for_the_same_source_cannot_mask_a_wrong_name() {
    for rel in MARKETPLACES {
        let doc = json!({"plugins": [
            {"name": "crafted", "source": source(rel)},
            {"name": "craft", "source": source(rel)}
        ]});
        assert!(!problems(rel, &doc.to_string(), "craft").is_empty());
    }
}
