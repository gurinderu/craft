use clap::Parser;

use super::*;
use crate::run::RunArgs;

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
    // A saved root that is gone is passed over, as if none were saved: for the one found above the
    // executable where there is one. A test binary built outside the checkout (a target directory
    // elsewhere, as the review's mutants copy builds) has none above it (realm @nick/craft, #939).
    let gone = d.path().join("gone");
    let unsaved = root_of(None, None);
    assert_eq!(root_of(None, Some(&gone)), unsaved);
    if let Some(above) = find_craft_root() {
        assert_eq!(unsaved, Ok(above));
    }
    root_of(Some(&d.path().join("none")), None).unwrap_err();
}

/// Set in the test binary run again by [`a_gone_saved_root_is_passed_over_for_an_installed_copy`]:
/// that run is the probe, with Claude Code's installed copy of this version where the variable says.
const INSTALLED_PROBE: &str = "CRAFT_ROOT_INSTALLED_PROBE";

/// A gone saved root is passed over for the root a run with none saved takes, whatever the build's
/// layout: the probe, run from a copy of this test binary outside any checkout with an installed
/// copy of this version, finds no root above its binary and takes that copy — the two answers are
/// that copy, never two refusals (realm @nick/craft, #939).
#[test]
fn a_gone_saved_root_is_passed_over_for_an_installed_copy() {
    if std::env::var_os(INSTALLED_PROBE).is_some() {
        assert_eq!(
            find_craft_root(),
            None,
            "the probe runs outside any checkout"
        );
        let gone = tempfile::tempdir().unwrap().path().join("gone");
        let unsaved = root_of(None, None).expect("an installed copy is a root");
        assert_eq!(root_of(None, Some(&gone)), Ok(unsaved.clone()));
        let config = std::env::var_os("CLAUDE_CONFIG_DIR").unwrap();
        assert!(unsaved.starts_with(config), "{unsaved:?}");
        return;
    }
    let config = tempfile::tempdir().unwrap();
    let copy = config
        .path()
        .join("plugins/cache/craft/craft")
        .join(env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(copy.join(".claude-plugin")).unwrap();
    std::fs::write(copy.join(".claude-plugin/plugin.json"), "{}").unwrap();
    // This binary copied where no plugin root lies above it, as a build outside the checkout is.
    let outside = tempfile::tempdir().unwrap();
    let probe = outside.path().join("probe");
    std::fs::copy(std::env::current_exe().unwrap(), &probe).unwrap();
    let run = || {
        std::process::Command::new(&probe)
            .args([
                "run::args::tests::a_gone_saved_root_is_passed_over_for_an_installed_copy",
                "--exact",
                "--test-threads=1",
            ])
            .env(INSTALLED_PROBE, "1")
            .env("CLAUDE_CONFIG_DIR", config.path())
            .output()
    };
    // A fork of another test's thread may hold the fresh copy open for writing a moment.
    let out = (0..20)
        .find_map(|_| match run() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                None
            }
            other => Some(other),
        })
        .expect("the copy stayed busy")
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// What a resume is refused for before any step: `--all-lenses` beside it, or a directory that
/// exists and holds no run; a start, a run's directory, and one that does not exist are not.
#[test]
fn a_resume_is_refused_before_any_step_only_for_all_lenses_or_a_directory_with_no_run() {
    let d = tempfile::tempdir().unwrap();
    let refused = |argv: &[&str]| {
        let cli = Cli::try_parse_from([&["craft", "--backend", "codex"], argv].concat()).unwrap();
        crate::run::resume_refused(&cli.run)
    };
    let empty = d.path().join("empty");
    let held = d.path().join("held");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&held).unwrap();
    std::fs::write(held.join("state.json"), "{}").unwrap();
    let (empty, held) = (empty.to_str().unwrap(), held.to_str().unwrap());
    assert_eq!(refused(&[]), None);
    assert_eq!(refused(&["--all-lenses"]), None);
    assert_eq!(refused(&["--run", held]), None);
    assert_eq!(refused(&["--run", "/nonexistent/run"]), None);
    assert_eq!(
        refused(&["--run", empty]),
        Some(format!("{empty} holds no run (no state.json) to resume"))
    );
    assert_eq!(
        refused(&["--run", held, "--all-lenses"]),
        Some(
            "--all-lenses goes with a start: a resumed run keeps the lenses it started with".into()
        )
    );
}
