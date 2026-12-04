//! The engines' arguments judged as the engines judged them: each rule, the words it says and the
//! class it files.

mod audit;
mod launch;
mod review;
mod review_values;
mod triage;

use craft_store::js::Obj;

use super::{Mode, UNKNOWN_CLASS, parse, wrong_mode};

/// The object `text` holds.
pub(super) fn obj(text: &str) -> Obj {
    parse(text).unwrap()
}

#[test]
fn only_a_json_object_is_an_engines_arguments() {
    assert_eq!(obj(r#"{"b":1,"a":2}"#).iter().count(), 2);
    for (text, said) in [
        ("[1]", "they are [1], not an object"),
        (r#""x""#, r#"they are "x", not an object"#),
        ("null", "they are null, not an object"),
    ] {
        let r = parse(text).unwrap_err();
        assert_eq!(
            r.why,
            format!("the engine's arguments cannot be read: {said}. Nothing ran.")
        );
        assert_eq!(r.class, UNKNOWN_CLASS);
    }
    let r = parse("{nope").unwrap_err();
    assert!(
        r.why
            .starts_with("the engine's arguments cannot be read: they are not JSON ("),
        "{}",
        r.why
    );
}

#[test]
fn the_keys_keep_the_order_they_were_given_in() {
    let keys: Vec<String> = obj(r#"{"zeta":1,"alpha":2}"#)
        .iter()
        .map(|(k, _)| k.to_utf8_lossy())
        .collect();
    assert_eq!(keys, ["zeta", "alpha"]);
}

#[test]
fn a_command_asked_for_another_mode_says_which() {
    for (mode, said) in [
        (Mode::Start, "a new run"),
        (Mode::Resume, "a resumed run (run=)"),
        (
            Mode::Comment,
            "a finished run's findings published (run= with comment=true)",
        ),
        (Mode::Gate, "the gate alone (gateOnly=true)"),
    ] {
        let r = wrong_mode("review", mode, "craft review start");
        assert_eq!(
            r.why,
            format!(
                "review: its arguments ask for {said}, which `craft review start` does not run. Nothing ran."
            )
        );
        assert_eq!(r.class, UNKNOWN_CLASS, "{mode:?}");
    }
}
