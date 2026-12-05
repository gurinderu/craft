//! The audit engine's arguments: every refusal at once with its class, the paths as given, the
//! budgets as whole numbers, the switches on unless given false.

use super::super::audit::{Options, read};
use super::super::{Mode, Refusal};
use super::obj;

const BUDGET_CLASS: &str = "a budget argument refused — not a positive whole number, nothing ran";

fn options(text: &str) -> Options {
    read(&obj(text)).unwrap()
}

fn refused(text: &str) -> Vec<Refusal> {
    read(&obj(text)).unwrap_err()
}

#[test]
fn one_path_a_list_of_paths_or_none_each_as_given_a_number_read_as_its_digits() {
    assert_eq!(options(r#"{"path":"src"}"#).paths, ["src"]);
    assert_eq!(
        options(r#"{"path":["src","lib dir","-dash"," pad "]}"#).paths,
        ["src", "lib dir", "-dash", " pad "]
    );
    assert_eq!(options(r#"{"path":7}"#).paths, ["7"]);
    assert!(options("{}").paths.is_empty());
    assert!(
        options(r#"{"path":null}"#).paths.is_empty(),
        "null is absent"
    );
}

#[test]
fn a_number_that_is_no_finite_one_is_no_path() {
    use craft_store::js::{Js, Obj};
    let r = read(&Obj::new().with("path", Js::Num(f64::INFINITY))).unwrap_err();
    assert_eq!(
        r[0].class,
        "`path` refused — not a path an agent can quote, nothing ran"
    );
}

#[test]
fn a_path_given_empty_or_unquotable_is_refused() {
    for value in [
        r#""""#,
        r#"" ""#,
        r#"["src",""]"#,
        r#""a\tb""#,
        r#"["ok",{"p":1}]"#,
        "[]",
        "true",
    ] {
        let r = refused(&format!(r#"{{"path":{value}}}"#));
        assert_eq!(
            r[0].why,
            format!(
                "path={value} refused: each path must be a non-blank string with no control character. Nothing ran."
            )
        );
        assert_eq!(
            r[0].class,
            "`path` refused — not a path an agent can quote, nothing ran"
        );
    }
}

#[test]
fn the_budgets_are_whole_numbers_from_a_number_or_a_string() {
    let o = options(r#"{"batchBytes":150000,"lensAgents":" 4 "}"#);
    assert_eq!((o.batch_bytes, o.lens_agents), (Some(150_000), Some(4)));
    assert_eq!(
        (options("{}").batch_bytes, options("{}").lens_agents),
        (None, None)
    );
    let null = options(r#"{"batchBytes":null,"lensAgents":null}"#);
    assert_eq!((null.batch_bytes, null.lens_agents), (None, None));
    assert_eq!(
        options(r#"{"lensAgents":"9999999999999999"}"#).lens_agents,
        Some(9_999_999_999_999_999)
    );
    assert_eq!(
        options(r#"{"lensAgents":150000.0}"#).lens_agents,
        Some(150_000)
    );
}

#[test]
fn a_budget_that_is_no_positive_whole_number_is_refused_for_either_budget() {
    for value in [
        "0",
        "-1",
        r#""""#,
        r#"" ""#,
        r#""1.5""#,
        r#""ten""#,
        "true",
        "[3]",
        r#""0x10""#,
        r#""1e3""#,
        "1.5",
        r#""01""#,
        r#""12345678901234567""#,
    ] {
        for key in ["batchBytes", "lensAgents"] {
            let r = refused(&format!(r#"{{"{key}":{value}}}"#));
            assert_eq!(r.len(), 1, "{key}={value}");
            assert_eq!(
                r[0].why,
                format!("{key}={value} refused: not a positive whole number. Nothing ran.")
            );
            assert_eq!(r[0].class, BUDGET_CLASS);
        }
    }
}

#[test]
fn every_refusal_at_once_in_the_order_the_engine_said_them() {
    let r =
        refused(r#"{"run":"/r/run","path":"src","batchBytes":"x","repo":"rel","depth":"light"}"#);
    let whys: Vec<&str> = r.iter().map(|r| r.why.as_str()).collect();
    assert_eq!(whys.len(), 4, "{whys:?}");
    assert!(whys[0].starts_with("audit cannot honour `depth`: not an argument it takes (it takes path, batchBytes, lensAgents, gate, dimensions, priorDecisions, _recalled, _recallDegraded, craftRoot, craftBin, repo, run)."), "{}", whys[0]);
    assert!(
        whys[1].starts_with("audit cannot honour `path`, `batchBytes` beside run="),
        "{}",
        whys[1]
    );
    assert!(
        whys[2].starts_with("batchBytes=\"x\" refused"),
        "{}",
        whys[2]
    );
    assert!(whys[3].starts_with("repo=\"rel\" refused"), "{}", whys[3]);
}

#[test]
fn a_resume_keeps_its_repository_and_binary_options_and_a_null_start_option_is_absent() {
    let o =
        options(r#"{"run":"/r/run","repo":"/repo","craftRoot":"/root","craftBin":"/bin/craft"}"#);
    assert_eq!(
        [
            &o.common.run,
            &o.common.repo,
            &o.common.craft_root,
            &o.common.craft_bin
        ],
        ["/r/run", "/repo", "/root", "/bin/craft"]
    );
    assert_eq!(o.mode(), Mode::Resume);
    for extra in [
        r#""path":null"#,
        r#""batchBytes":null"#,
        r#""lensAgents":null"#,
    ] {
        read(&obj(&format!(r#"{{"run":"/r/run",{extra}}}"#))).unwrap();
    }
    assert_eq!(options("{}").mode(), Mode::Start);
}

#[test]
fn a_switch_is_on_when_absent_or_null_and_off_only_as_given() {
    for key in ["gate", "dimensions"] {
        let on = |text: &str| {
            let o = options(text);
            if key == "gate" { o.gate } else { o.dimensions }
        };
        assert!(on("{}"));
        assert!(on(&format!(r#"{{"{key}":null}}"#)));
        assert!(on(&format!(r#"{{"{key}":true}}"#)));
        assert!(!on(&format!(r#"{{"{key}":false}}"#)));
        for value in [r#""off""#, r#""false""#, "0", "1", "[]"] {
            let r = refused(&format!(r#"{{"{key}":{value}}}"#));
            assert_eq!(
                r[0].why,
                format!("{key}={value} refused: not true or false. Nothing ran.")
            );
            assert_eq!(
                r[0].class,
                format!("`{key}` refused — not true or false, nothing ran")
            );
        }
        let r = refused(&format!(r#"{{"run":"/r/run","{key}":false}}"#));
        assert!(
            r[0].why.contains(&format!("`{key}` beside run=")),
            "{}",
            r[0].why
        );
    }
}

#[test]
fn the_launchers_records_and_recall_are_taken_as_given() {
    let o =
        options(r#"{"priorDecisions":[{"id":"d"}],"_recalled":true,"_recallDegraded":" cut "}"#);
    assert_eq!(o.prior_decisions, Some(serde_json::json!([{ "id": "d" }])));
    assert!(o.launch.recalled);
    assert_eq!(o.launch.recall_degraded, "cut");
    assert_eq!(
        options(r#"{"priorDecisions":"x"}"#).prior_decisions,
        Some(serde_json::json!("x")),
        "a string is handed on for the start to refuse"
    );
    assert_eq!(options(r#"{"priorDecisions":null}"#).prior_decisions, None);
    let r = refused(r#"{"_recallDegraded":"cut"}"#);
    assert_eq!(
        r[0].why,
        "_recallDegraded is taken only beside _recalled=true"
    );
    assert_eq!(r[0].class, "a memory argument refused — nothing ran");
}

#[test]
fn records_holding_an_unpaired_surrogate_are_refused_by_name_beside_the_rest() {
    for text in [
        r#"{"priorDecisions":["\ud800"],"batchBytes":0}"#,
        r#"{"priorDecisions":[{"title":"a\udc00b"}],"batchBytes":0}"#,
        r#"{"priorDecisions":[{"\ud800":1}],"batchBytes":0}"#,
    ] {
        let r = refused(text);
        assert_eq!(r.len(), 2, "every refusal at once: {r:?}");
        let memory = r
            .iter()
            .find(|r| r.why.starts_with("priorDecisions"))
            .unwrap_or_else(|| panic!("{r:?}"));
        assert_eq!(
            memory.why,
            "priorDecisions refused: it holds an unpaired surrogate (half of a UTF-16 pair alone), which no JSON reader past JavaScript keeps. Nothing ran."
        );
        assert_eq!(memory.class, "a memory argument refused — nothing ran");
    }
}
