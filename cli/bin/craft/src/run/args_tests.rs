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
fn agy_validates_model_names_from_the_flag_and_the_environment() {
    let from_both = |spec: &str| {
        [
            host(&["--backend", "agy", &format!("--models={spec}")], &[]),
            host(&["--backend", "agy"], &[("MODELS", spec)]),
        ]
    };
    let longest = "m".repeat(120);
    for (spec, name) in [
        ("7", "7"),
        ("opus=A.b_c:d/e-f", "A.b_c:d/e-f"),
        (&longest, &longest),
    ] {
        for result in from_both(spec) {
            assert_eq!(result.unwrap().models["opus"], name);
        }
    }
    for name in [".m", "_m", ":m", "/m", "-m", "m@x", "mé", &"m".repeat(121)] {
        for result in from_both(name) {
            assert_eq!(
                result.unwrap_err(),
                format!("--models {name:?} is not a model name")
            );
        }
    }
    for pair in ["haiku=-m", "haiku=m*", "giant=m"] {
        let spec = format!("opus=good,{pair}");
        for result in from_both(&spec) {
            assert_eq!(
                result.unwrap_err(),
                format!("--models {spec:?}: {pair:?} is not <opus|sonnet|haiku>=<model>")
            );
        }
    }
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

/// The file that marks a plugin as the review's.
const RULES: &str = "skills/review-rules/SKILL.md";

/// A plugin root at `p`, the files `held` beside its manifest.
fn plugin_at(p: &Path, held: &[&str]) -> PathBuf {
    for file in [".claude-plugin/plugin.json"].iter().chain(held) {
        let at = p.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, "{}").unwrap();
    }
    p.to_owned()
}

/// The root given wins; absent, a resume takes the one its run saved, when it is still a plugin
/// root (realm @nick/craft, node #855).
#[test]
fn a_resume_runs_in_the_root_its_run_saved_unless_given_another() {
    let d = tempfile::tempdir().unwrap();
    let plugin = |name: &str| plugin_at(&d.path().join(name), &[RULES]);
    let (given, saved) = (plugin("given"), plugin("saved"));
    assert_eq!(
        root_among(Some(&given), Some(&saved), None, FOUND),
        Ok(given)
    );
    assert_eq!(
        root_among(None, Some(&saved), None, FOUND),
        Ok(saved.clone())
    );
    // A saved root that is gone is passed over, as if none were saved: for the one found above the
    // executable where there is one. A test binary built outside the checkout (a target directory
    // elsewhere, as the review's mutants copy builds) has none above it (realm @nick/craft, #939).
    let gone = d.path().join("gone");
    let unsaved = root_among(None, None, None, FOUND);
    assert_eq!(root_among(None, Some(&gone), None, FOUND), unsaved);
    if let Some(above) = find_craft_root() {
        assert_eq!(unsaved, Ok(above));
    }
    root_among(Some(&d.path().join("none")), None, None, FOUND).unwrap_err();
}

/// The host's own package of this version comes after a root given, saved or above the
/// executable, and before Claude Code's copy — for an OpenCode run alone (realm @nick/craft, node
/// #953).
#[test]
fn the_host_s_package_is_taken_only_where_no_root_is_given_saved_or_above() {
    let d = tempfile::tempdir().unwrap();
    let plugin = |name: &str| plugin_at(&d.path().join(name), &[RULES]);
    let (given, saved, package, claude) = (
        plugin("given"),
        plugin("saved"),
        plugin("package"),
        plugin("claude"),
    );
    let (cached, installed) = (
        |_: &dyn Fn(&str)| Some(package.clone()),
        || Some(claude.clone()),
    );
    let found = |above: &'static dyn Fn() -> Option<PathBuf>| Finders {
        above,
        package: &cached,
        installed: &installed,
    };
    let nothing_above: &'static dyn Fn() -> Option<PathBuf> = &|| None;
    assert_eq!(
        root_among(Some(&given), None, Some(&|_| {}), found(nothing_above)),
        Ok(given.clone())
    );
    assert_eq!(
        root_among(None, Some(&saved), Some(&|_| {}), found(nothing_above)),
        Ok(saved.clone())
    );
    assert_eq!(
        root_among(None, None, Some(&|_| {}), found(nothing_above)),
        Ok(package.clone())
    );
    assert_eq!(
        root_among(None, None, None, found(nothing_above)),
        Ok(claude.clone())
    );
    let root_above = plugin("above");
    let above = Finders {
        above: &|| Some(root_above.clone()),
        ..found(nothing_above)
    };
    assert_eq!(
        root_among(None, None, Some(&|_| {}), above),
        Ok(root_above.clone())
    );
}

/// A root craft finds by itself — saved, above the executable, the host's package — is passed
/// over when it holds none of the review's skills, be it an empty plugin or the developer's, for
/// the next that does; with none left, the run is refused naming the flag. A root the user names
/// is taken by its manifest alone.
#[test]
fn a_found_root_without_the_review_s_skills_does_not_end_the_search() {
    let d = tempfile::tempdir().unwrap();
    let empty = plugin_at(&d.path().join("empty"), &[]);
    let developer = plugin_at(
        &d.path().join("developer"),
        &["skills/rust-unsafe/SKILL.md"],
    );
    let review = plugin_at(&d.path().join("review"), &[RULES]);
    let said = std::cell::RefCell::new(String::new());
    let log: &dyn Fn(&str) = &|l| l.clone_into(&mut said.borrow_mut());
    for lacking in [&empty, &developer] {
        let (nothing, held) = (|| None, || Some(review.clone()));
        let lacks = || Some(lacking.clone());
        let (no_package, package) = (
            |_: &dyn Fn(&str)| None,
            |_: &dyn Fn(&str)| Some(review.clone()),
        );
        let lacking_package = |_: &dyn Fn(&str)| Some(lacking.clone());
        let nowhere = Finders {
            above: &nothing,
            package: &no_package,
            installed: &nothing,
        };
        let installed = Finders {
            installed: &held,
            ..nowhere
        };
        let taken =
            |saved: Option<&Path>, found: Finders<'_>| root_among(None, saved, Some(log), found);
        let saved = Some(lacking.as_path());
        assert_eq!(taken(saved, installed), Ok(review.clone()), "saved");
        let above = Finders {
            above: &held,
            ..nowhere
        };
        assert_eq!(taken(saved, above), Ok(review.clone()), "saved, then above");
        let above = Finders {
            above: &lacks,
            package: &package,
            ..nowhere
        };
        assert_eq!(taken(None, above), Ok(review.clone()), "above");
        let packaged = Finders {
            package: &lacking_package,
            ..installed
        };
        assert_eq!(taken(None, packaged), Ok(review.clone()), "the package");
        let passed_over = format!(
            "{} is not taken as the plugin root: it holds none",
            lacking.display()
        );
        assert!(said.borrow().contains(&passed_over), "{said:?}");
        let all = Finders {
            above: &lacks,
            package: &lacking_package,
            ..nowhere
        };
        let why = taken(saved, all).unwrap_err();
        assert!(why.contains("--craft-root"), "{why}");
        assert_eq!(
            root_among(Some(lacking), Some(&review), Some(log), installed),
            Ok(lacking.clone()),
            "named by the user"
        );
    }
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
        let unsaved = root_among(None, None, None, FOUND).expect("an installed copy is a root");
        assert_eq!(
            root_among(None, Some(&gone), None, FOUND),
            Ok(unsaved.clone())
        );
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
    std::fs::create_dir_all(copy.join("skills/review-rules")).unwrap();
    std::fs::write(copy.join("skills/review-rules/SKILL.md"), "").unwrap();
    // This binary copied where no plugin root lies above it, as a build outside the checkout is.
    let outside = tempfile::tempdir().unwrap();
    let probe = outside.path().join("probe");
    // A `cp` child makes the copy, so no write handle of this process leaks into another test's
    // child and keeps the copy busy (realm @nick/craft, node #489).
    let copied = std::process::Command::new("cp")
        .arg(std::env::current_exe().unwrap())
        .arg(&probe)
        .status()
        .unwrap();
    assert!(copied.success(), "cp of the test binary");
    let out = std::process::Command::new(&probe)
        .args([
            "run::args::tests::a_gone_saved_root_is_passed_over_for_an_installed_copy",
            "--exact",
            "--test-threads=1",
        ])
        .env(INSTALLED_PROBE, "1")
        .env("CLAUDE_CONFIG_DIR", config.path())
        .output()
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

/// OpenCode's cache is `XDG_CACHE_HOME`'s when it names one, an empty one as none, else the
/// home's `.cache`: the copy found there of this release is the one taken (realm @nick/craft, node
/// #953).
#[test]
fn opencode_s_package_is_looked_for_where_its_cache_is() {
    let d = tempfile::tempdir().unwrap();
    let lay = |cache: &Path| {
        let generation = cache.join("opencode/npm/git-craft-a/1");
        let package = generation.join("node_modules/craft-opencode");
        let manifest = package.join("integrations/claude-code/.claude-plugin");
        std::fs::create_dir_all(&manifest).unwrap();
        let version = env!("CARGO_PKG_VERSION");
        std::fs::write(
            manifest.join("plugin.json"),
            format!(r#"{{"version": "{version}"}}"#),
        )
        .unwrap();
        std::fs::create_dir_all(package.join("skills")).unwrap();
        std::fs::write(
            generation.join("package.json"),
            format!(r#"{{"dependencies": {{"craft-opencode": "github:gurinderu/craft#opencode-v{version}"}}}}"#),
        )
        .unwrap();
        package
            .canonicalize()
            .unwrap()
            .join("integrations/claude-code")
    };
    let (xdg, home) = (d.path().join("xdg"), d.path().join("home"));
    let (in_xdg, in_home) = (lay(&xdg), lay(&home.join(".cache")));
    let env_of = |xdg: Option<&Path>| {
        let home = home.clone();
        let xdg = xdg.map(Path::to_path_buf);
        move |k: &str| match k {
            "XDG_CACHE_HOME" => xdg.clone(),
            "HOME" => Some(home.clone()),
            _ => None,
        }
    };
    assert_eq!(package_in(&env_of(Some(&xdg)), &|_| {}), Some(in_xdg));
    assert_eq!(package_in(&env_of(None), &|_| {}), Some(in_home));
    assert_eq!(dir_in(Some("".into())), None);
    assert_eq!(dir_in(Some("/c".into())), Some(PathBuf::from("/c")));
    assert_eq!(dir_in(None), None);
}
