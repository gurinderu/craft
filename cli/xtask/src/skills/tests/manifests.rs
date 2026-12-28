use super::super::MANIFEST;
use super::super::manifests::{CODEX, MARKETPLACES, problems};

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
