use serde_json::{Value, json};

use super::super::MANIFEST;
use super::super::manifests::{CODEX, MARKETPLACES, Shipped, problems};
use crate::plugins::MARKETPLACE;

const CRAFT: Shipped<'_> = Shipped {
    name: "craft",
    version: "0.72.0",
};
const SPLIT: Shipped<'_> = Shipped {
    name: "craft-review",
    version: "0.73.0",
};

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
            let got = problems(rel, src, CRAFT);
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
            let want = if rel == CODEX {
                format!("does not name the plugin `craft`, which {MANIFEST} ships")
            } else {
                let source = &today(rel)["plugins"][0]["source"];
                format!("no entry `craft`, expected one from {source}")
            };
            assert_eq!(problems(rel, src, CRAFT), [want], "{rel}: {src}");
        }
    }
}

#[test]
fn an_invalid_primary_name_is_left_to_the_inventory_check() {
    for rel in [CODEX].into_iter().chain(MARKETPLACES) {
        for name in ["", "crafted"] {
            assert!(problems(rel, "{}", Shipped { name, ..CRAFT }).is_empty());
        }
    }
}

fn today(rel: &str) -> Value {
    let src = std::fs::read_to_string(crate::root().join(rel)).unwrap();
    serde_json::from_str(&src).unwrap()
}

const URL: &str = "https://github.com/gurinderu/craft.git";

fn url(at: &str) -> Value {
    json!({"source": "url", "url": URL, "ref": at})
}

fn local(path: &str) -> Value {
    json!({"source": "local", "path": path})
}

fn subdir(at: &str, path: &str) -> Value {
    json!({"source": "git-subdir", "url": URL, "ref": at, "path": path})
}

fn market(entries: &[(&str, Value)]) -> Value {
    let entries = entries.iter();
    let entries = entries.map(|(name, source)| json!({"name": name, "source": source}));
    json!({"name": MARKETPLACE, "plugins": entries.collect::<Vec<_>>()})
}

/// The marketplace `rel` as the rename leaves it at `version`, and, once `moved`, as the second merge does.
pub(super) fn split(rel: &str, version: &str, moved: bool) -> Value {
    let tag = format!("codex-v{version}");
    let [review, developer, whole, left] = if rel == MARKETPLACES[0] {
        [
            url("claude-code-review"),
            url("claude-code-developer"),
            url("claude-code-plugin"),
            json!("./integrations/moved/claude-code"),
        ]
    } else {
        [
            subdir(&tag, "craft-review"),
            subdir(&tag, "craft-developer"),
            url("v0.72.0"),
            local("./integrations/moved/codex"),
        ]
    };
    market(&[
        ("craft", if moved { left } else { whole }),
        ("craft-review", review),
        ("craft-developer", developer),
    ])
}

#[test]
fn todays_marketplaces_and_those_after_each_merge_agree_with_the_table() {
    for rel in MARKETPLACES {
        let mut stages = vec![(today(rel), CRAFT)];
        for moved in [false, true] {
            // The rename is merged before release-please moves the version.
            for version in ["0.72.0", "0.73.0"] {
                stages.push((split(rel, version, moved), Shipped { version, ..SPLIT }));
            }
        }
        for (mut doc, shipped) in stages {
            assert_eq!(problems(rel, &doc.to_string(), shipped), [""; 0], "{doc}");
            let foreign = json!({"name": "other", "source": {"source": "url", "url": "https://github.com/notgurinderu/craft.git"}});
            doc["plugins"].as_array_mut().unwrap().push(foreign);
            assert_eq!(problems(rel, &doc.to_string(), shipped), [""; 0], "{doc}");
        }
    }
}

/// One edit of a marketplace that agrees with the table: the entry taken out (none when empty), the name and source of
/// the one put in (none when the name is empty), and what its refusal says was expected.
type Edit<'a> = (&'a str, &'a str, Value, &'a str);

/// Each edit of `doc` is refused, in a line for the name it leaves without an entry and a line for the entry it puts in.
fn refused(rel: &str, doc: &Value, shipped: Shipped<'_>, edits: &[Edit<'_>]) {
    for (gone, name, source, expected) in edits {
        let mut doc = doc.clone();
        let entries = doc["plugins"].as_array_mut().unwrap();
        entries.retain(|e| e["name"] != *gone);
        let mut starts = Vec::new();
        if !gone.is_empty() && gone != name {
            starts.push(format!("no entry `{gone}`, expected one from "));
        }
        if !name.is_empty() {
            entries.push(json!({"name": name, "source": source}));
            starts.push(format!("entry `{name}` takes {source}, expected "));
        }
        let got = problems(rel, &doc.to_string(), shipped);
        let told = got
            .iter()
            .zip(&starts)
            .all(|(line, start)| line.starts_with(start));
        assert!(got.len() == starts.len() && told, "{doc}: {got:#?}");
        assert!(
            got.last().unwrap().contains(expected),
            "{expected}: {got:#?}"
        );
    }
}

const NOT_YET: &str = "`craft-review`, whose plugins are not published yet";
const NONE: &str = "expected no such entry while ";
const CRAFTS: &str = "expected that source under the name `craft`";

#[test]
#[rustfmt::skip]
fn while_craft_ships_each_marketplace_offers_craft_alone_from_todays_source() {
    let foreign = json!({"source": "url", "url": "https://example.invalid/x.git"});
    let [claude, codex] = MARKETPLACES;
    let whole = "\"ref\":\"claude-code-plugin\"";
    refused(claude, &today(claude), CRAFT, &[
        ("craft", "", Value::Null, whole),
        ("craft", "craft", foreign.clone(), whole),
        ("craft", "craft", url("main"), whole),
        ("craft", "craft", json!({"source": "url", "url": "https://github.com/fork/craft.git", "ref": "claude-code-plugin"}), whole),
        ("craft", "craft", json!({"source": "git", "url": URL, "ref": "claude-code-plugin"}), whole),
        ("craft", "craft", url("claude-code-review"), NOT_YET),
        ("craft", "craft", json!("./integrations/moved/claude-code"), NOT_YET),
        ("craft", "craft-review", url("claude-code-plugin"), CRAFTS),
        ("craft", "crafted", url("claude-code-plugin"), CRAFTS),
        ("", "craft-developer", url("claude-code-developer"), NOT_YET),
        ("", "craft-developer", foreign, NONE),
        ("", "other", json!("./integrations/pi"), NONE),
        ("", "other", json!({"source": "github", "repo": "gurinderu/craft"}), NONE),
        ("", "other", json!({"source": "url", "url": "https://github.com/Gurinderu/craft/"}), NONE),
        ("", "other", json!({"source": "url", "url": "git@github.com:gurinderu/craft.git#main"}), NONE),
    ]);
    refused(codex, &today(codex), CRAFT, &[
        ("craft", "", Value::Null, "\"path\":\".\""),
        ("craft", "craft", local("./integrations/moved/codex"), NOT_YET),
        ("craft", "craft", url("v0.72.0"), NOT_YET),
        ("", "craft-review", subdir("codex-v0.72.0", "craft-review"), NOT_YET),
        ("", "other", local("./unrelated"), NONE),
    ]);
}

#[test]
#[rustfmt::skip]
fn once_craft_review_ships_each_plugin_and_the_left_behind_one_stand_on_their_own_sources() {
    let [claude, codex] = MARKETPLACES;
    for moved in [false, true] {
        let (review, left) = ("\"ref\":\"claude-code-review\"", " or \"./integrations/moved/claude-code\"");
        refused(claude, &split(claude, "0.73.0", moved), SPLIT, &[
            ("craft", "", Value::Null, left),
            ("craft-review", "", Value::Null, review),
            ("craft-developer", "", Value::Null, "\"ref\":\"claude-code-developer\""),
            ("craft-review", "craft-review", url("claude-code-developer"), review),
            ("craft-review", "craft-review", url("claude-code-plugin"), review),
            ("craft", "craft", url("claude-code-review"), left),
            ("craft", "craft", json!("./integrations/moved/codex"), left),
            ("", "other", url("claude-code-plugin"), CRAFTS),
        ]);
        let (tag, older) = ("\"ref\":\"codex-v0.73.0\"", "(or an older release's tag)");
        refused(codex, &split(codex, "0.73.0", moved), SPLIT, &[
            ("craft", "", Value::Null, older),
            ("craft-review", "", Value::Null, tag),
            ("craft-developer", "", Value::Null, tag),
            ("craft", "craft", local("."), "; what stands there is `craft-review` now"),
            ("craft", "craft", url("v0.73.1"), older),
            ("craft", "craft", url("v0.100.0"), older),
            ("craft", "craft", url("v0.72"), older),
            ("craft", "craft", url("v0.072.0"), older),
            ("craft", "craft", url("main"), older),
            ("craft-review", "craft-review", subdir("codex-v0.72.0", "craft-review"), tag),
            ("craft-review", "craft-review", subdir("codex-v0.73.0", "craft-developer"), tag),
            ("craft-review", "craft-review", url("codex-v0.73.0"), tag),
        ]);
    }
}

#[test]
fn a_second_entry_of_a_name_is_refused_though_each_agrees_with_the_table() {
    let [claude, _] = MARKETPLACES;
    let plugin = || ("craft", url("claude-code-plugin"));
    let twice = market(&[plugin(), plugin()]).to_string();
    let want = ["entry `craft` stands twice, expected once"];
    assert_eq!(problems(claude, &twice, CRAFT), want);
}
