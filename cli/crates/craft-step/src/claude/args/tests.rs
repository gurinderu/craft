//! The engines' arguments judged as the engines judged them: each rule, the words it says and the
//! class it files.

mod audit;
mod launch;
mod review;
mod review_values;
mod triage;

use craft_store::js::Obj;

use super::{
    Mode, Refusal, UNKNOWN_CLASS, UNREAD_CLASS, other_run, parse, refused_value, taken, wrong_mode,
};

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
            format!(
                "the engine's arguments did not reach the binary as one JSON object: {said}. Nothing ran — their hand-off garbled them, not the caller: launch the run again."
            )
        );
        assert_eq!(r.class, UNREAD_CLASS);
    }
    let r = parse("{nope").unwrap_err();
    assert!(
        r.why.starts_with(
            "the engine's arguments did not reach the binary as one JSON object: they are not JSON ("
        ),
        "{}",
        r.why
    );
    assert_eq!(r.class, UNREAD_CLASS);
}

#[test]
fn the_driver_reads_the_class_of_arguments_that_did_not_arrive_as_a_lost_step() {
    let driver = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../integrations/shared/cli-step-args.mjs");
    let source = std::fs::read_to_string(&driver).unwrap();
    assert!(
        source.contains(UNREAD_CLASS),
        "{} names the class the binary prints",
        driver.display()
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
                "review: its arguments ask for {said}, which `craft review start` does not run. Nothing ran — the hand-off garbled the command or its arguments, not the caller."
            )
        );
        assert_eq!(
            r.class, UNREAD_CLASS,
            "{mode:?}: the driver chose the command from these arguments"
        );
    }
}

#[test]
fn a_command_given_another_run_than_its_arguments_name_says_both() {
    let r = other_run(
        "audit",
        "/r/a",
        std::path::Path::new("/r/b"),
        "craft audit submit",
    );
    assert_eq!(
        r.why,
        r#"audit: its arguments name run="/r/a", not the run `craft audit submit` was given ("/r/b"). Nothing ran — the hand-off garbled the command or its arguments, not the caller."#
    );
    assert_eq!(
        r.class, UNREAD_CLASS,
        "the driver built --run from these arguments"
    );
}

#[test]
fn a_value_only_the_run_judges_is_refused_in_the_kinds_words_with_the_class_of_the_reviews_values()
{
    let r = refused_value("triage", "a triage needs a source");
    assert_eq!(r.why, "triage: a triage needs a source. Nothing ran.");
    assert_eq!(
        r.class,
        "an argument value triage cannot use was refused, nothing ran"
    );
    assert_eq!(
        refused_value("review", "x").class,
        super::review::VALUE_CLASS,
        "the review's own value refusals file the same class"
    );
}

/// Whether reading `a` as `engine`'s arguments (`audit` for any but the other two) refuses a key it
/// does not take.
fn refuses_a_key(engine: &str, a: &Obj) -> bool {
    let unknown = |r: &Refusal| r.class == UNKNOWN_CLASS;
    match engine {
        "review" => super::review::read(a).err().is_some_and(|r| unknown(&r)),
        "triage-findings" => super::triage::read(a)
            .err()
            .is_some_and(|v| v.iter().any(unknown)),
        _ => super::audit::read(a)
            .err()
            .is_some_and(|v| v.iter().any(unknown)),
    }
}

#[test]
fn taken_lists_the_keys_each_reading_takes() {
    for engine in ["review", "triage-findings", "audit"] {
        let keys = taken(engine).unwrap();
        assert!(keys.contains(&"repo"), "{engine}");
        for k in keys {
            assert!(
                !refuses_a_key(engine, &obj(&format!(r#"{{"{k}":null}}"#))),
                "{engine} refused `{k}`, which taken() lists"
            );
        }
        assert!(refuses_a_key(engine, &obj(r#"{"intent":"x"}"#)), "{engine}");
    }
    assert_eq!(taken("rust-audit"), None);
}
