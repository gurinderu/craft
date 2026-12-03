use clap::Parser;

use super::*;
use crate::run::RunArgs;
use crate::run::rerun::driven;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    run: RunArgs,
}

fn host(argv: &[&str], vars: &[(&str, &str)]) -> Result<Host, String> {
    let cli = Cli::try_parse_from([&["craft"], argv].concat()).map_err(|e| e.to_string())?;
    let env = |what: &str| {
        vars.iter()
            .find(|(k, _)| *k == what)
            .map(|(_, v)| (*v).to_owned())
    };
    host_with(&cli.run.host, &env)
}

#[test]
fn pi_thinks_by_the_flag_then_its_variable_then_the_tier() {
    let tiered = host(&["--backend", "pi"], &[]).unwrap();
    assert_eq!(tiered.thinking["opus"], "high");
    let env = host(&["--backend", "pi"], &[("THINKING", "haiku=off")]).unwrap();
    assert_eq!(env.thinking["haiku"], "off");
    assert_eq!(env.thinking["sonnet"], "medium");
    let flag = host(
        &["--backend", "pi", "--thinking", "max"],
        &[("THINKING", "nonsense")],
    )
    .unwrap();
    assert!(flag.thinking.values().all(|l| l == "max"));
}

#[test]
fn a_bad_level_or_another_hosts_thinking_is_refused() {
    let why = host(&["--backend", "pi", "--thinking", "huge"], &[]).unwrap_err();
    assert!(why.contains("not a thinking level"), "{why}");
    assert!(why.starts_with("--thinking "), "the flag is named: {why}");
    let why = host(&["--backend", "pi"], &[("THINKING", "opus=huge")]).unwrap_err();
    assert!(
        why.starts_with("CRAFT_PI_THINKING "),
        "the env is named: {why}"
    );
    let why = host(&["--backend", "codex", "--thinking", "high"], &[]).unwrap_err();
    assert!(why.contains("pi's alone"), "{why}");
    let codex = host(&["--backend", "codex"], &[("THINKING", "huge")]).unwrap();
    assert!(codex.thinking.is_empty());
}

#[test]
fn delta_is_a_start_flag_the_hosts_run_takes() {
    let cli = Cli::try_parse_from(["craft", "--backend", "codex", "--fresh", "--delta"]).unwrap();
    assert!(cli.run.start.delta && cli.run.start.fresh);
    let plain = Cli::try_parse_from(["craft", "--backend", "codex"]).unwrap();
    assert!(!plain.run.start.delta);
}

#[test]
fn the_lens_agent_budget_is_a_start_flag_of_at_least_one() {
    let cli = Cli::try_parse_from(["craft", "--backend", "codex", "--lens-agents", "120"]).unwrap();
    assert_eq!(cli.run.start.lens_agents, Some(120));
    let plain = Cli::try_parse_from(["craft", "--backend", "codex"]).unwrap();
    assert_eq!(
        plain.run.start.lens_agents, None,
        "absent: the default budget"
    );
    assert!(Cli::try_parse_from(["craft", "--backend", "codex", "--lens-agents", "0"]).is_err());
}

#[test]
fn all_lenses_is_a_start_flag_the_hosts_run_takes() {
    let cli = Cli::try_parse_from(["craft", "--backend", "codex", "--all-lenses"]).unwrap();
    assert!(cli.run.start.all_lenses);
    let plain = Cli::try_parse_from(["craft", "--backend", "codex"]).unwrap();
    assert!(!plain.run.start.all_lenses);
}

/// A run this command drives is resumed with each flag that shapes how its tasks run, as given;
/// one the environment set stays the environment's; a delegated run's resume is its tool's (realm
/// @nick/craft, nodes #855, #856).
#[test]
fn a_resume_is_given_the_flags_that_shape_how_tasks_run() {
    let parse = |argv: &[&str]| Cli::try_parse_from([&["craft"], argv].concat()).unwrap();
    let bare = driven(&parse(&["--backend", "codex"]).run.host);
    assert_eq!((bare.backend.as_str(), bare.flags.len()), ("codex", 0));
    let all = driven(
        &parse(&[
            "--backend",
            "pi",
            "--concurrency",
            "2",
            "--host-bin",
            "/h/pi",
            "--thinking",
            "max",
            "--models",
            "a/b",
            "--events",
            "json",
        ])
        .run
        .host,
    );
    let flags: Vec<(&str, &str)> = all
        .flags
        .iter()
        .map(|(f, v)| (f.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        flags,
        [
            ("--models", "a/b"),
            ("--thinking", "max"),
            ("--host-bin", "/h/pi"),
            ("--concurrency", "2")
        ]
    );
    let delegated = driven(
        &parse(&[
            "--backend",
            "opencode",
            "--events",
            "json",
            "--delegate",
            "--models",
            "a/b",
        ])
        .run
        .host,
    );
    assert!(delegated.flags.is_empty(), "{delegated:?}");
}

/// The root given wins; absent, a resume takes the one its run saved, when it is still a plugin
/// root (realm @nick/craft, node #855).
#[test]
fn a_resume_runs_in_the_root_its_run_saved_unless_given_another() {
    let d = tempfile::tempdir().unwrap();
    let plugin = |name: &str| {
        let p = d.path().join(name);
        std::fs::create_dir_all(p.join(".claude-plugin")).unwrap();
        std::fs::write(p.join(".claude-plugin/plugin.json"), "{}").unwrap();
        p
    };
    let (given, saved) = (plugin("given"), plugin("saved"));
    assert_eq!(root_of(Some(&given), Some(&saved)), Ok(given));
    assert_eq!(root_of(None, Some(&saved)), Ok(saved.clone()));
    // A saved root that is gone is passed over, for the one found above the executable.
    let gone = d.path().join("gone");
    assert_ne!(root_of(None, Some(&gone)), Ok(gone));
    root_of(Some(&d.path().join("none")), None).unwrap_err();
}
