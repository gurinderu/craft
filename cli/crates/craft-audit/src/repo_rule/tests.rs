use serde_json::{Value, json};

use super::{cap, counted};

fn ruled(sev: &str, level: &str) -> Value {
    json!({"severity": sev, "harmLevel": level, "why": "w", "file": "a.rs", "line": 1,
        "repoRule": {"file": "AGENTS.md", "text": "no file over 150 lines"}})
}

#[test]
fn a_broken_repository_rule_above_medium_is_lowered_to_medium_saying_why() {
    for sev in ["Critical", "High"] {
        let got = cap(&ruled(sev, "repo-rule"));
        assert_eq!(got["severity"], "Medium", "{got}");
        let why = got["why"].as_str().unwrap();
        assert!(why.starts_with("w (lowered to Medium from "), "{why}");
        assert!(why.contains(sev), "{why}");
        assert!(why.contains("alone never blocks"), "{why}");
        assert_eq!(counted(&ruled(sev, "repo-rule")), "Medium");
    }
}

#[test]
fn a_broken_repository_rule_at_medium_or_below_and_any_other_harm_are_left_as_they_are() {
    for f in [
        ruled("Medium", "repo-rule"),
        ruled("Low", "repo-rule"),
        ruled("Info", "repo-rule"),
        ruled("High", "security"),
        ruled("Critical", "outage"),
        json!({"severity": "High", "why": "w"}),
    ] {
        assert_eq!(cap(&f), f);
        assert_eq!(counted(&f), f["severity"].as_str().unwrap());
    }
}
