//! A run stopped on a step the driver lost, its cause chosen by the binary from what the driver
//! saw of that step (realm @nick/craft, nodes #638, #731).

use serde_json::{Value, json};

use super::super::{Kind, Lost, UnfinishedArgs, filed_by};
use super::{args, store_of};

fn not_run(a: &UnfinishedArgs) -> Value {
    let store = tempfile::tempdir().unwrap();
    let got = filed_by(Kind::Triage, a, &store_of(store.path())).unwrap();
    let file = got["file"].as_str().unwrap();
    let rec: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    rec["notRun"][1].clone()
}

#[test]
fn a_lost_start_files_the_cause_the_binary_chooses_from_what_the_driver_saw() {
    let repo = tempfile::tempdir().unwrap();
    let lost = |harness: bool, limit: Option<&str>| UnfinishedArgs {
        cwd: repo.path().to_path_buf(),
        cause: None,
        lost: Some(Lost::Start),
        harness,
        limit: limit.map(str::to_owned),
        ..args(None)
    };
    // The pace's give-up on the request rate is filed for the rate (realm @nick/craft, node #921).
    let rate = format!("{}: 429", craft_step::stop::RATE_GIVE_UP);
    for (harness, limit, line) in [
        (
            true,
            Some("weekly"),
            "stopped: the harness refused a service command",
        ),
        (
            false,
            Some("weekly"),
            "stopped: the usage limit was reached",
        ),
        (false, None, "stopped: the run could not start or resume"),
        (
            false,
            Some(&rate),
            "stopped: the provider kept refusing for its request rate",
        ),
    ] {
        assert_eq!(
            not_run(&lost(harness, limit)),
            json!(line),
            "{harness} {limit:?}"
        );
    }
}

#[test]
fn harness_and_limit_belong_to_a_lost_step() {
    use clap::{Args, FromArgMatches};
    let parse = |argv: &[&str]| {
        let cmd = UnfinishedArgs::augment_args(clap::Command::new("x"));
        cmd.try_get_matches_from(argv)
            .map_err(|e| e.to_string())
            .and_then(|m| UnfinishedArgs::from_arg_matches(&m).map_err(|e| e.to_string()))
    };
    let refused = parse(&["x", "--cause", "step", "--harness"]).unwrap_err();
    assert!(refused.contains("--harness"), "{refused}");
    parse(&["x", "--cause", "step", "--lost", "step"]).unwrap_err();
    let ok = parse(&["x", "--lost", "step", "--harness", "--limit", "w"]).unwrap();
    assert_eq!((ok.lost, ok.harness), (Some(Lost::Step), true));
}
