use clap::Parser;

use super::*;
use crate::run::RunArgs;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    run: RunArgs,
}

/// Where a test's run starts its tasks.
const REPO: &str = "/r/repo";

fn host(argv: &[&str]) -> HostArgs {
    Cli::try_parse_from([&["craft"], argv].concat())
        .unwrap()
        .run
        .host
}

/// A run this command drives is resumed with each flag that shapes how its tasks run, as given;
/// one the environment set stays the environment's; a delegated run's resume is its tool's (realm
/// @nick/craft, nodes #855, #856).
#[test]
fn a_resume_is_given_the_flags_that_shape_how_tasks_run() {
    let bare = driven(&host(&["--backend", "codex"]), Path::new(REPO));
    assert_eq!((bare.backend.as_str(), bare.flags.len()), ("codex", 0));
    let all = driven(
        &host(&[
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
        ]),
        Path::new(REPO),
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
        &host(&[
            "--backend",
            "opencode",
            "--events",
            "json",
            "--delegate",
            "--models",
            "a/b",
        ]),
        Path::new(REPO),
    );
    assert!(delegated.flags.is_empty(), "{delegated:?}");
}

/// A host binary named by a path is resumed by that path made absolute where the run's tasks
/// start it — inside the repository on Unix, never the directory craft was started in — so the
/// line runs from any directory; one named bare is found on the PATH again, as at the start.
#[test]
fn a_host_bin_path_is_resumed_absolute_where_the_tasks_start_it() {
    let repo = tempfile::tempdir().unwrap();
    let here = std::env::current_dir().unwrap();
    assert_ne!(repo.path(), here);
    let flag = |argv: &[&str]| driven(&host(argv), repo.path()).flags[0].1.clone();
    let started = if cfg!(windows) {
        here.clone()
    } else {
        repo.path().to_owned()
    };
    assert_eq!(
        flag(&[
            "--backend",
            "pi",
            "--cwd",
            "elsewhere",
            "--host-bin",
            "bin/pi"
        ]),
        started.join("bin/pi").display().to_string()
    );
    assert_eq!(flag(&["--backend", "pi", "--host-bin", "pi"]), "pi");
    let absolute = here.join("pi").display().to_string();
    assert_eq!(
        flag(&["--backend", "pi", "--host-bin", &absolute]),
        absolute
    );
}

/// A resume that runs its tasks in another root than the one its run saved says which and why;
/// in the saved one, or with none saved, it says nothing.
#[test]
fn a_resume_in_another_root_than_its_saved_one_notes_it() {
    let d = tempfile::tempdir().unwrap();
    let saved = d.path().join("saved");
    std::fs::create_dir_all(saved.join(".claude-plugin")).unwrap();
    std::fs::write(saved.join(".claude-plugin/plugin.json"), "{}").unwrap();
    let other = d.path().join("other");
    assert_eq!(root_note(&saved, Some(&saved), false), None);
    assert_eq!(root_note(&other, None, false), None);
    let named = format!(
        "this resume ran its tasks in the craft plugin root {}, not {} its start saved: another was named (--craft-root or CRAFT_ROOT)",
        other.display(),
        saved.display()
    );
    assert_eq!(root_note(&other, Some(&saved), true), Some(named));
    std::fs::remove_dir_all(&saved).unwrap();
    let gone = format!(
        "this resume ran its tasks in the craft plugin root {}, not {} its start saved: it is no longer a craft plugin root",
        other.display(),
        saved.display()
    );
    assert_eq!(root_note(&other, Some(&saved), false), Some(gone));
}

/// A run that saved an empty root saved none: a resume never takes the directory it runs in.
#[test]
fn an_empty_saved_root_is_none() {
    assert_eq!(saved_root(None), None);
    assert_eq!(saved_root(Some("")), None);
    assert_eq!(
        saved_root(Some("/p/craft")),
        Some(PathBuf::from("/p/craft"))
    );
}

/// A resume whose run's state cannot be saved says so, naming why, and that its resume lines may
/// name an earlier command; the run is not refused for it.
#[test]
fn a_state_that_cannot_be_told_its_driver_is_said() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("state.json.tmp")).unwrap();
    assert_eq!(
        redriven(d.path(), &Driven::default(), &[]),
        Ok(()),
        "no state: left for the step"
    );
    assert_eq!(
        unsaid(&"disk full"),
        "⚠️ the run's state could not be told which command drives it now (disk full); its resume lines may name an earlier one"
    );
}
