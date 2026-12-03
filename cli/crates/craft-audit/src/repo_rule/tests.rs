use serde_json::{Value, json};

use super::{cap, counted};

fn ruled(sev: &str, level: &str) -> Value {
    json!({"severity": sev, "harmLevel": level, "why": "w", "file": "a.rs", "line": 1,
        "repoRule": {"file": "AGENTS.md", "text": "no file over 150 lines", "form": true}})
}

/// A finding breaking a written rule about what the code must do, its `form` as given.
fn behaviour(sev: &str, form: Option<Value>) -> Value {
    let mut f = ruled(sev, "repo-rule");
    f["repoRule"] = json!({"file": "AGENTS.md", "text": "every migration must be reversible"});
    if let Some(form) = form {
        f["repoRule"]["form"] = form;
    }
    f
}

#[test]
fn a_broken_form_rule_above_medium_is_lowered_to_medium_saying_why() {
    for sev in ["Critical", "High"] {
        let got = cap(&ruled(sev, "repo-rule"));
        assert_eq!(got["severity"], "Medium", "{got}");
        let why = got["why"].as_str().unwrap();
        assert!(why.starts_with("w (lowered to Medium from "), "{why}");
        assert!(why.contains(sev), "{why}");
        assert!(
            why.contains("a broken form rule of the repository"),
            "{why}"
        );
        assert!(why.contains("alone never blocks"), "{why}");
        assert_eq!(counted(&ruled(sev, "repo-rule")), "Medium");
    }
}

#[test]
fn a_form_rule_at_medium_or_below_any_other_rule_and_any_other_harm_are_left_as_they_are() {
    for f in [
        ruled("Medium", "repo-rule"),
        ruled("Low", "repo-rule"),
        ruled("Info", "repo-rule"),
        ruled("High", "security"),
        ruled("Critical", "outage"),
        json!({"severity": "High", "why": "w"}),
        behaviour("High", None),
        behaviour("High", Some(json!(false))),
        behaviour("Critical", Some(json!("true"))),
    ] {
        assert_eq!(cap(&f), f);
        assert_eq!(counted(&f), f["severity"].as_str().unwrap());
    }
}
