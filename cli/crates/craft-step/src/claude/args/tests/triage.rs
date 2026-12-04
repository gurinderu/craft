//! The triage engine's arguments: every refusal at once with its class, the lists as the JSON the
//! start reads, the paths kept for the agents to quote.

use super::super::triage::read;
use super::super::{Mode, REPO_CLASS, UNKNOWN_CLASS};
use super::obj;

const KEYS: &str =
    "pr, report, base, prBase, priorLedger, priorDecisions, craftRoot, craftBin, repo, run";

#[test]
fn a_relative_path_and_a_repo_no_agent_can_cd_to_are_refused_together_each_with_its_class() {
    let r = read(&obj(
        r#"{"report":"/r.md","repo":"rel/repo","craftBin":"bin/craft"}"#,
    ))
    .unwrap_err();
    assert_eq!(r.len(), 2);
    assert_eq!(
        r[0].why,
        "repo=\"rel/repo\" refused: repo= must be an absolute path. Nothing ran — pass the absolute path of the repository's checkout, or leave it out to work in the session's own checkout."
    );
    assert_eq!(r[0].class, REPO_CLASS);
    assert_eq!(
        r[1].why,
        "craftBin=\"bin/craft\" refused: not an absolute path. Nothing ran."
    );
    assert_eq!(
        r[1].class,
        "a path argument refused — not an absolute path an agent can quote, nothing ran"
    );
}

#[test]
fn the_lists_become_the_json_the_start_reads_a_given_string_passed_as_it_is() {
    let o = read(&obj(r#"{"pr":7,"priorLedger":[{"stable_id":"a"}],"priorDecisions":"[{\"id\":\"d\"}]","craftBin":"/b/craft"}"#)).unwrap();
    assert_eq!(o.pr, "7");
    assert_eq!(o.prior_ledger.as_deref(), Some(r#"[{"stable_id":"a"}]"#));
    assert_eq!(o.prior_decisions.as_deref(), Some(r#"[{"id":"d"}]"#));
    assert_eq!(o.common.craft_bin, "/b/craft");
    assert_eq!(o.mode(), Mode::Start);
    let none = read(&obj(
        r#"{"priorLedger":"","priorDecisions":null,"report":""}"#,
    ))
    .unwrap();
    assert_eq!(
        (none.prior_ledger, none.prior_decisions, none.report),
        (None, None, String::new())
    );
}

#[test]
fn a_text_argument_is_its_string_form_when_given() {
    let o = read(&obj(
        r#"{"report":"/r.md","base":"HEAD","prBase":"main","pr":"12"}"#,
    ))
    .unwrap();
    assert_eq!(
        [o.report, o.base, o.pr_base, o.pr],
        ["/r.md", "HEAD", "main", "12"]
    );
    let falsy = read(&obj(r#"{"pr":0,"base":false}"#)).unwrap();
    assert_eq!([falsy.pr, falsy.base], ["", ""]);
}

#[test]
fn an_argument_it_does_not_take_is_named_in_the_order_given_with_every_one_it_takes() {
    let r = read(&obj(r#"{"zz":1,"depth":"light"}"#)).unwrap_err();
    assert_eq!(r.len(), 1);
    assert_eq!(
        r[0].why,
        format!(
            "triage-findings cannot honour `zz`, `depth`: not an argument it takes (it takes {KEYS}). Nothing ran — re-launch without them."
        )
    );
    assert_eq!(r[0].class, UNKNOWN_CLASS);
    let one = read(&obj(r#"{"depth":"light"}"#)).unwrap_err();
    assert!(
        one[0].why.ends_with("re-launch without it."),
        "{}",
        one[0].why
    );
}

#[test]
fn run_refuses_every_start_option_given() {
    for (key, value) in [
        ("pr", "7"),
        ("report", r#""/r.md""#),
        ("base", r#""HEAD""#),
        ("prBase", r#""main""#),
        ("priorLedger", "[]"),
        ("priorDecisions", r#""[{}]""#),
    ] {
        let r = read(&obj(&format!(r#"{{"run":"/r/run","{key}":{value}}}"#))).unwrap_err();
        assert_eq!(
            r[0].why,
            format!(
                "triage-findings cannot honour `{key}` beside run=: a resumed run keeps its start options. Drop them to resume it, or start a new run to change them. Nothing ran."
            )
        );
        assert_eq!(
            r[0].class,
            "start options beside run= were refused, nothing ran"
        );
    }
    let null = read(&obj(r#"{"run":"/r/run","pr":null}"#)).unwrap();
    assert_eq!(null.mode(), Mode::Resume);
}

#[test]
fn a_resume_keeps_its_repository_and_binary_options() {
    let o = read(&obj(
        r#"{"run":"/r/run","repo":"/repo","craftRoot":"/root","craftBin":"C:\\b\\craft.exe"}"#,
    ))
    .unwrap();
    assert_eq!(
        [
            &o.common.run,
            &o.common.repo,
            &o.common.craft_root,
            &o.common.craft_bin
        ],
        ["/r/run", "/repo", "/root", "C:\\b\\craft.exe"]
    );
    assert_eq!(o.mode(), Mode::Resume);
}

#[test]
fn a_repo_given_as_nothing_is_none_and_each_bad_one_says_why() {
    for none in [r#""""#, "null", "false"] {
        assert_eq!(
            read(&obj(&format!(r#"{{"repo":{none}}}"#)))
                .unwrap()
                .common
                .repo,
            ""
        );
    }
    for (value, why) in [
        ("7", "it is not a path"),
        (r#"" ""#, "it is blank"),
        (r#""/a\tb""#, "it holds a control character"),
        (r#""~/w""#, "repo= must be an absolute path"),
    ] {
        let r = read(&obj(&format!(r#"{{"repo":{value}}}"#))).unwrap_err();
        assert_eq!(
            r[0].why,
            format!(
                "repo={value} refused: {why}. Nothing ran — pass the absolute path of the repository's checkout, or leave it out to work in the session's own checkout."
            )
        );
    }
}

#[test]
fn a_path_given_as_nothing_is_none_and_a_quotable_one_is_absolute_with_no_control_character() {
    let o = read(&obj(r#"{"craftBin":"","craftRoot":false,"run":null}"#)).unwrap();
    assert_eq!(
        [o.common.craft_bin, o.common.craft_root, o.common.run],
        ["", "", ""]
    );
    for value in [r#""/a\u0001b""#, "true", r#""d:x""#] {
        let r = read(&obj(&format!(r#"{{"craftRoot":{value}}}"#))).unwrap_err();
        assert_eq!(
            r[0].why,
            format!("craftRoot={value} refused: not an absolute path. Nothing ran.")
        );
    }
    read(&obj(r#"{"craftRoot":"/a\u007fb"}"#)).expect_err("DEL is a control character");
}

#[test]
fn a_list_holding_an_unpaired_surrogate_is_refused_by_name_beside_the_rest_never_replaced() {
    for key in ["priorLedger", "priorDecisions"] {
        for value in [r#""[\"a\ud800\"]""#, r#"["\udc00"]"#, r#"[{"\ud800":1}]"#] {
            let r = read(&obj(&format!(r#"{{"zz":1,"{key}":{value}}}"#))).unwrap_err();
            assert_eq!(r.len(), 2, "every refusal at once: {r:?}");
            assert_eq!(
                r[1].why,
                format!(
                    "{key} refused: it holds an unpaired surrogate (half of a UTF-16 pair alone), which no JSON reader past JavaScript keeps. Nothing ran."
                ),
                "{value}"
            );
            assert_eq!(
                r[1].class,
                "an argument value triage cannot use was refused, nothing ran"
            );
        }
    }
    let o = read(&obj(r#"{"priorLedger":"[\"😀\"]"}"#)).unwrap();
    assert_eq!(
        o.prior_ledger.as_deref(),
        Some(r#"["😀"]"#),
        "a pair is one character"
    );
}

#[test]
fn an_unknown_name_shows_each_character_that_is_no_printable_ascii_escaped() {
    let r = read(&obj(
        r#"{"de\u200bpth":1,"a`b\\c":2,"zz\u202e\u009b":3,"\ud83d\ude00":4}"#,
    ))
    .unwrap_err();
    assert!(
        r[0].why.starts_with(
            r"triage-findings cannot honour `de\u200bpth`, `a\u0060b\u005cc`, `zz\u202e\u009b`, `\ud83d\ude00`: not an argument it takes"
        ),
        "{}",
        r[0].why
    );
    let known = read(&obj(r#"{"depth":1}"#)).unwrap_err();
    assert!(
        known[0]
            .why
            .starts_with("triage-findings cannot honour `depth`:"),
        "an ASCII name as it stands: {}",
        known[0].why
    );
}
