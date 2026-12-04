//! Each value the review takes, checked and defaulted the one way, or the first one refused.

use super::super::review::{Options, read};
use super::obj;
use super::review::refused;

fn options(text: &str) -> Options {
    read(&obj(text)).unwrap()
}

fn why(text: &str) -> String {
    refused(text).why
}

#[test]
fn nothing_given_is_every_default() {
    let o = options("{}");
    assert_eq!(
        o,
        Options {
            gate: true,
            ..Options::default()
        }
    );
}

#[test]
fn the_base_is_a_ref_name_of_the_characters_git_refs_hold() {
    for ok in [
        "v0.17.0",
        "origin/main",
        "HEAD~2",
        "a@b^",
        "x".repeat(200).as_str(),
    ] {
        assert_eq!(options(&format!(r#"{{"base":"{ok}"}}"#)).base, ok);
    }
    assert_eq!(options(r#"{"base":""}"#).base, "");
    assert_eq!(options(r#"{"base":null}"#).base, "");
    for bad in [r#""-x""#, r#""a b""#, r#"".x""#, "7", r#""a{b""#] {
        assert_eq!(
            why(&format!(r#"{{"base":{bad}}}"#)),
            format!("review: base={bad} is not a ref name. Nothing ran.")
        );
    }
    let long = "x".repeat(201);
    read(&obj(&format!(r#"{{"base":"{long}"}}"#))).unwrap_err();
}

#[test]
fn the_depth_is_light_or_full() {
    assert_eq!(options(r#"{"depth":"light"}"#).depth, "light");
    assert_eq!(options(r#"{"depth":"full"}"#).depth, "full");
    assert_eq!(options(r#"{"depth":""}"#).depth, "");
    assert_eq!(
        why(r#"{"depth":"deep"}"#),
        r#"review: depth="deep" is not light or full. Nothing ran."#
    );
    assert_eq!(
        why(r#"{"depth":5}"#),
        "review: depth=5 is not light or full. Nothing ran."
    );
}

#[test]
fn the_round_chain_takes_booleans_and_a_whole_number_of_rounds() {
    let o = options(r#"{"fresh":true,"delta":true,"fullEvery":0}"#);
    assert_eq!((o.fresh, o.delta, o.full_every), (true, true, Some(0)));
    assert_eq!(options(r#"{"fullEvery":-0}"#).full_every, Some(0));
    assert_eq!(
        options(r#"{"fullEvery":4294967295}"#).full_every,
        Some(u32::MAX)
    );
    for (key, bad) in [("fresh", r#""yes""#), ("delta", "1")] {
        assert_eq!(
            why(&format!(r#"{{"{key}":{bad}}}"#)),
            format!("review: {key}={bad} is not true or false. Nothing ran.")
        );
    }
    for bad in ["-1", "1.5", r#""3""#, "4294967296"] {
        assert_eq!(
            why(&format!(r#"{{"fullEvery":{bad}}}"#)),
            format!("review: fullEvery={bad} is not a whole number of rounds. Nothing ran.")
        );
    }
}

#[test]
fn each_switch_is_a_boolean_with_its_default() {
    let o =
        options(r#"{"strict":true,"allLenses":true,"gate":false,"unitScope":true,"comment":true}"#);
    assert_eq!(
        (o.strict, o.all_lenses, o.gate, o.unit_scope, o.comment),
        (true, true, false, true, true)
    );
    for key in ["strict", "allLenses", "gate", "unitScope", "comment"] {
        assert_eq!(
            why(&format!(r#"{{"{key}":"yes"}}"#)),
            format!(r#"review: {key}="yes" is not true or false. Nothing ran."#)
        );
    }
    assert!(options(r#"{"gate":null}"#).gate);
}

#[test]
fn the_extra_lenses_are_names_joined_off_or_nothing() {
    assert_eq!(options(r#"{"extraLenses":["a","b"]}"#).extra_lenses, "a,b");
    assert_eq!(options(r#"{"extraLenses":" a b "}"#).extra_lenses, "a b");
    for off in ["false", "[]", r#"" ""#] {
        assert_eq!(
            options(&format!(r#"{{"extraLenses":{off}}}"#)).extra_lenses,
            "off",
            "{off}"
        );
    }
    for bad in [r#"{"a":1}"#, "true", r#"["a",2]"#, r#""a\nb""#] {
        assert_eq!(
            why(&format!(r#"{{"extraLenses":{bad}}}"#)),
            format!("review: extraLenses={bad} is not a list of agent names. Nothing ran.")
        );
    }
}

#[test]
fn the_path_is_trimmed_text_with_no_control_character() {
    assert_eq!(options(r#"{"path":" crates/a "}"#).path, "crates/a");
    assert_eq!(
        why(r#"{"path":["crates/a"]}"#),
        r#"review: path=["crates/a"] is not a path. Nothing ran."#
    );
    assert_eq!(
        why(r#"{"path":"a\tb"}"#),
        r#"review: path="a\tb" is not a path. Nothing ran."#
    );
}

#[test]
fn the_launch_options_and_the_launchers_records_are_taken() {
    let o = options(
        r#"{"optional":"all","_via":"audit","_recalled":true,"_recallDegraded":"x","priorDecisions":[{"id":1}]}"#,
    );
    assert_eq!(
        (
            o.launch.optional.as_str(),
            o.launch.via.as_str(),
            o.launch.recalled
        ),
        ("all", "audit", true)
    );
    assert_eq!(o.prior_decisions, Some(serde_json::json!([{ "id": 1 }])));
    assert_eq!(
        why(r#"{"optional":7}"#),
        "review: optional=7 is not true, all or a list of lens names. Nothing ran."
    );
    assert_eq!(
        why(r#"{"_recallDegraded":"x"}"#),
        "review: _recallDegraded is taken only beside _recalled=true. Nothing ran."
    );
}

#[test]
fn records_holding_an_unpaired_surrogate_are_refused_by_name() {
    for text in [
        r#"{"priorDecisions":["\ud800"]}"#,
        r#"{"priorDecisions":[{"title":"a\udc00b"}]}"#,
        r#"{"priorDecisions":[{"\ud800":1}]}"#,
    ] {
        let r = refused(text);
        assert_eq!(
            r.why,
            "review: priorDecisions refused: it holds an unpaired surrogate (half of a UTF-16 pair alone), which no JSON reader past JavaScript keeps. Nothing ran."
        );
        assert_eq!(r.class, super::super::review::VALUE_CLASS);
    }
    assert_eq!(
        options(r#"{"priorDecisions":["\ud83d\ude00"]}"#).prior_decisions,
        Some(serde_json::json!(["😀"])),
        "a pair is one character"
    );
}

#[test]
fn the_first_value_refused_is_the_one_said() {
    assert_eq!(
        why(r#"{"depth":"deep","base":"-x","craftBin":"rel"}"#),
        r#"review: craftBin="rel" is not an absolute path. Nothing ran."#
    );
    assert_eq!(
        why(r#"{"depth":"deep","base":"-x"}"#),
        r#"review: base="-x" is not a ref name. Nothing ran."#
    );
    assert_eq!(
        why(r#"{"comment":1,"strict":2}"#),
        "review: strict=2 is not true or false. Nothing ran."
    );
}
