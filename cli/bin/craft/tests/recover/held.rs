//! `craft review recover` over a review the binary itself held on the usage limit (a real submit
//! with `--limit`, its state stopped as the binary stops it): read in full it ends on that stop's
//! step, read in brief on that brief status, nothing filed again either way; and the held brief
//! status `content/parity/recover-endings.json` hands the JavaScript drivers carries every field
//! the real one does, by name and kind — a field the binary's status renames turns this red.

use std::path::Path;

use serde_json::{Value, json};

use super::{craft, ending, review_started};

fn records(home: &Path) -> usize {
    std::fs::read_to_string(home.join(".craft/runs/index.jsonl"))
        .map(|t| t.lines().count())
        .unwrap_or_default()
}

/// The held brief status the parity file holds.
fn parity_held() -> Value {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/parity/recover-endings.json");
    let held: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    held.get("cases")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|c| c.get("name") == Some(&json!("a review held stopped, read in brief")))
        .and_then(|c| c.pointer("/printed/brief"))
        .cloned()
        .unwrap()
}

/// Each field of `held`, nested ones too, is in `real` and of the same kind.
fn same_shape(held: &Value, real: &Value, at: &str) {
    let kind = |v: &Value| std::mem::discriminant(v);
    assert_eq!(kind(held), kind(real), "{at}: {held} against {real}");
    if let (Value::Object(h), Value::Object(r)) = (held, real) {
        for (k, v) in h {
            let got = r.get(k);
            assert!(got.is_some(), "{at}.{k} is not in {real}");
            same_shape(v, got.unwrap(), &format!("{at}.{k}"));
        }
    }
}

#[test]
fn a_review_the_binary_held_on_the_limit_ends_on_its_stop_read_in_full_or_in_brief() {
    let tmp = tempfile::tempdir().unwrap();
    let run = review_started(tmp.path());
    let held: Value = serde_json::from_str(&craft(
        &["review", "submit", "--run", &run, "--limit", "weekly"],
        tmp.path(),
    ))
    .unwrap();
    assert_eq!(held["stopped"]["cause"], json!("limit"), "{held}");
    let filed = records(tmp.path());
    let full = ending(&["review", "recover", "--run", &run], tmp.path());
    assert_eq!(full["ending"], json!("finished"), "{full}");
    assert_eq!(
        (
            &full["step"]["stopped"]["cause"],
            &full["step"]["stopped"]["text"]
        ),
        (&json!("limit"), &json!("weekly")),
        "{full}"
    );
    let brief = ending(&["review", "recover", "--run", &run, "--brief"], tmp.path());
    assert_eq!(brief["ending"], json!("unread"), "{brief}");
    let b = &brief["brief"];
    assert_eq!(
        (
            &b["stopped"],
            &b["done"],
            &b["stop"]["cause"],
            &b["stop"]["text"]
        ),
        (
            &json!(true),
            &json!(false),
            &json!("limit"),
            &json!("weekly")
        ),
        "{brief}"
    );
    assert_eq!(b["filing"]["kept"], json!(true), "{brief}");
    assert_eq!(records(tmp.path()), filed, "nothing filed again");
    assert!(
        !Path::new(&run).join("host-recovered-stop").exists(),
        "a run the binary holds is not fenced"
    );
    same_shape(&parity_held(), b, "brief");
}
