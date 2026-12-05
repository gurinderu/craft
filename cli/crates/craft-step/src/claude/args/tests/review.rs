//! The review engine's arguments it does not take, and the ones it cannot honour together: the
//! first refusal, with its class.

use super::super::review::{VALUE_CLASS, read};
use super::super::{Mode, REPO_CLASS, Refusal, UNKNOWN_CLASS};
use super::obj;

pub(super) fn refused(text: &str) -> Refusal {
    read(&obj(text)).unwrap_err()
}

const TAKEN: &str = "repo, base, depth, craftBin, craftRoot, fresh, delta, fullEvery, strict, allLenses, gate, priorDecisions, extraLenses, unitScope, path, comment, run, optional, _via, _recalled, _recallDegraded, gateOnly, gateFrom, pr";

#[test]
fn the_js_reviews_own_arguments_are_refused_each_with_why() {
    for (key, value, why) in [
        (
            "languages",
            r#"["rust"]"#,
            "each changed file goes to its profile (Rust, Nix, general); narrow with path=",
        ),
        (
            "deadlineMs",
            "1000",
            "the binary keeps no per-phase deadline table",
        ),
        (
            "unitBatches",
            "false",
            "the binary chooses unit mode's batches itself (unitScope=true)",
        ),
        (
            "unitBatchBudget",
            "400",
            "the binary chooses unit mode's batches itself (unitScope=true)",
        ),
        (
            "unitAgentCeiling",
            "9000",
            "the binary chooses unit mode's batches itself (unitScope=true)",
        ),
        (
            "costModel",
            "{}",
            "the binary chooses unit mode's batches itself (unitScope=true)",
        ),
        (
            "files",
            r#"["a.rs"]"#,
            "the change is read from git: narrow it with path= or base=",
        ),
        (
            "batch",
            "2",
            "the change is read from git: narrow it with path= or base=",
        ),
        (
            "maxRetries",
            "1",
            "the binary decides how often a task is asked again",
        ),
        (
            "_memory",
            r#""none""#,
            "the binary reads a launcher's recall only as records: pass them as priorDecisions, with _recalled=true",
        ),
        (
            "_memoryParts",
            "{}",
            "the binary reads a launcher's recall only as records: pass them as priorDecisions, with _recalled=true",
        ),
        (
            "_externals",
            "[]",
            "the binary reads a launcher's recall only as records: pass them as priorDecisions, with _recalled=true",
        ),
        (
            "_knownExternals",
            "[]",
            "the binary reads a launcher's recall only as records: pass them as priorDecisions, with _recalled=true",
        ),
    ] {
        let r = refused(&format!(r#"{{"{key}":{value}}}"#));
        assert_eq!(
            r.why,
            format!("review cannot honour `{key}`: {why}. Nothing ran.")
        );
        assert_eq!(r.class, UNKNOWN_CLASS);
    }
}

#[test]
fn an_unknown_argument_names_every_one_the_review_takes_after_the_js_reviews_own() {
    let r = refused(r#"{"intnet":"typo"}"#);
    assert_eq!(
        r.why,
        format!(
            "review cannot honour `intnet`: not an argument it takes (it takes {TAKEN}). Nothing ran — re-launch without it."
        )
    );
    let both = refused(r#"{"zz":2,"files":[],"intnet":1,"base":"main"}"#);
    assert_eq!(
        both.why,
        format!(
            "review cannot honour `files`: the change is read from git: narrow it with path= or base=. review cannot honour `zz`, `intnet`: not an argument it takes (it takes {TAKEN}). Nothing ran — re-launch without them."
        )
    );
}

#[test]
fn start_options_beside_run_are_refused_naming_each_even_null_and_comment_true_alone_is_taken() {
    let r = refused(r#"{"run":"/r","strict":true,"path":null}"#);
    assert_eq!(
        r.why,
        "review cannot honour `strict`, `path` beside run=: a resumed run goes on with the options it was started with, fixed in its state (only comment=true is taken beside it, to publish a finished run's findings). Drop them to resume it, or start a new review to change them. Nothing ran."
    );
    assert_eq!(r.class, VALUE_CLASS);
    assert!(
        refused(r#"{"run":"/r","comment":false}"#)
            .why
            .starts_with("review cannot honour `comment` beside run=")
    );
    assert!(
        refused(r#"{"run":"/r","comment":true,"depth":"full"}"#)
            .why
            .starts_with("review cannot honour `depth` beside run=")
    );
    let published = read(&obj(r#"{"run":"/r","comment":true,"pr":12}"#)).unwrap();
    assert_eq!((published.mode(), published.pr), (Mode::Comment, Some(12)));
    assert_eq!(read(&obj(r#"{"run":"/r"}"#)).unwrap().mode(), Mode::Resume);
    assert_eq!(
        read(&obj(r#"{"run":null,"strict":true}"#)).unwrap().mode(),
        Mode::Start,
        "a null run is none"
    );
}

#[test]
fn beside_gate_only_only_repo_base_the_binary_and_the_parent_stand() {
    let gate = read(&obj(r#"{"gateOnly":true,"repo":"/w","base":"main","craftBin":"/b","craftRoot":"/p","_via":"audit"}"#)).unwrap();
    assert_eq!(
        (gate.mode(), gate.base.as_str(), gate.repo.as_str()),
        (Mode::Gate, "main", "/w")
    );
    for (extra, named) in [
        (r#""depth":"light""#, "`depth`"),
        (r#""run":"/r""#, "`run`"),
        (r#""pr":3"#, "`pr`"),
        (r#""gate":false,"strict":null"#, "`strict`, `gate`"),
    ] {
        let r = refused(&format!(r#"{{"gateOnly":true,{extra}}}"#));
        assert_eq!(
            r.why,
            format!(
                "review cannot honour {named} beside gateOnly=true: the gate alone reads only the change against its base and runs no review. Nothing ran."
            )
        );
    }
    assert_eq!(
        refused(r#"{"gateOnly":"yes"}"#).why,
        r#"review: gateOnly="yes" is not true or false. Nothing ran."#
    );
    assert_eq!(
        read(&obj(r#"{"gateOnly":false}"#)).unwrap().mode(),
        Mode::Start
    );
}

#[test]
fn a_gate_from_beside_gate_false_and_a_pr_that_is_no_number_are_refused() {
    assert_eq!(
        refused(r#"{"gateFrom":"/g","gate":false}"#).why,
        "review cannot honour `gateFrom` beside gate=false: one takes the launching run's gate, the other asks for no gate. Nothing ran."
    );
    assert_eq!(read(&obj(r#"{"gateFrom":"/g"}"#)).unwrap().gate_from, "/g");
    assert_eq!(
        refused(r#"{"run":"/r","pr":3}"#).why,
        "review cannot honour `pr` beside run= without comment=true: pr= there names the pull request a finished run's findings are published on. Nothing ran."
    );
    for bad in ["0", r#""01""#, r#""12345678901""#, "null", r#""x""#, "1.5"] {
        assert_eq!(
            refused(&format!(r#"{{"pr":{bad}}}"#)).why,
            format!("review: pr={bad} is not a pull request number. Nothing ran.")
        );
    }
    assert_eq!(
        read(&obj(r#"{"pr":"4294967296"}"#)).unwrap().pr,
        Some(4_294_967_296)
    );
}

#[test]
fn a_repo_no_agent_can_cd_to_files_the_repo_class_any_other_value_the_value_class() {
    let r = refused(r#"{"repo":"work/repo"}"#);
    assert_eq!(
        r.why,
        r#"review: repo="work/repo" is not an absolute path. Nothing ran."#
    );
    assert_eq!(r.class, REPO_CLASS);
    let empty = refused(r#"{"repo":""}"#);
    assert_eq!(
        (empty.why.as_str(), empty.class.as_str()),
        (
            r#"review: repo="" is not an absolute path. Nothing ran."#,
            REPO_CLASS
        )
    );
    for key in ["craftBin", "craftRoot", "run", "gateFrom"] {
        let r = refused(&format!(r#"{{"{key}":"x"}}"#));
        assert_eq!(
            (r.why, r.class.as_str()),
            (
                format!(r#"review: {key}="x" is not an absolute path. Nothing ran."#),
                VALUE_CLASS
            )
        );
    }
    assert_eq!(
        refused(r#"{"craftBin":"craft.exe"}"#).why,
        r#"review: craftBin="craft.exe" is not an absolute path. Nothing ran."#
    );
    assert_eq!(
        read(&obj(r#"{"craftBin":"C:/b/craft.exe","repo":null}"#))
            .unwrap()
            .craft_bin,
        "C:/b/craft.exe"
    );
}
