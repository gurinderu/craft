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
            "--no-preflight",
            "--models",
            "a/b",
        ]),
        Path::new(REPO),
    );
    // Its tool gives its own, `--no-preflight` among them: the binary's line names none.
    assert!(delegated.flags.is_empty(), "{delegated:?}");
    assert!(delegated.switches.is_empty(), "{delegated:?}");
    assert_eq!(delegated.backend, "opencode", "{delegated:?}");
}

/// A run started with `--no-preflight` is resumed with it, given bare; a flag given empty is
/// given empty again, which is not its absence — the host's variable would fill an absent one
/// (realm @nick/craft, node #923).
#[test]
fn a_resume_keeps_the_preflight_off_and_an_empty_value() {
    let off = driven(
        &host(&["--backend", "codex", "--no-preflight", "--models", ""]),
        Path::new(REPO),
    );
    assert_eq!(off.flags, [("--models".to_owned(), String::new())]);
    assert_eq!(off.switches, ["--no-preflight"]);
    assert_eq!(
        off.command("review", Path::new("/r/run")),
        "craft review run --backend codex --run '/r/run' --models '' --no-preflight"
    );
    let on = driven(&host(&["--backend", "codex"]), Path::new(REPO));
    assert!(on.switches.is_empty(), "{on:?}");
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
    let lacking = format!(
        "this resume ran its tasks in the craft plugin root {}, not {} its start saved: it holds none of the review's skills",
        other.display(),
        saved.display()
    );
    assert_eq!(root_note(&other, Some(&saved), false), Some(lacking));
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

/// A review's state in `dir` that saved the plugin root `root`.
fn review_in(dir: &Path, root: &str) {
    let state = serde_json::json!({
        "version": craft_review::state::STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": root, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [], "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    });
    std::fs::write(dir.join("state.json"), state.to_string()).unwrap();
}

/// A resumed review is told, before any step, which command drives it, the root its tasks run in
/// — its prompts then name the skills there, not under the root its start saved — and why that is
/// another root (realm @nick/craft, nodes #855, #856).
#[test]
fn a_resumed_review_is_told_its_command_and_its_root() {
    let d = tempfile::tempdir().unwrap();
    review_in(d.path(), "/gone/craft");
    let by = driven(
        &host(&["--backend", "pi", "--concurrency", "2"]),
        Path::new(REPO),
    );
    let note = "this resume ran its tasks in /new/craft".to_owned();
    assert_eq!(
        redriven(
            d.path(),
            &by,
            Path::new("/new/craft"),
            std::slice::from_ref(&note)
        ),
        Ok(())
    );
    let state = craft_review::state::load(d.path()).unwrap();
    assert_eq!(state.driven, Some(by));
    assert_eq!(state.context.craft_root.as_deref(), Some("/new/craft"));
    assert_eq!(state.notes, [note]);
}

/// A resume whose run's state cannot be saved is told why, which its driver says with the warning
/// that its resume lines may name an earlier command; a state it cannot read is left for the step.
#[test]
fn a_state_that_cannot_be_told_its_driver_is_said() {
    let d = tempfile::tempdir().unwrap();
    let root = Path::new("/p/craft");
    assert_eq!(
        redriven(d.path(), &Driven::default(), root, &[]),
        Ok(()),
        "no state: left for the step"
    );
    review_in(d.path(), "/p/craft");
    std::fs::create_dir(d.path().join("state.json.tmp")).unwrap();
    let why = redriven(d.path(), &Driven::default(), root, &[]).unwrap_err();
    assert!(why.contains("state.json.tmp"), "{why}");
    assert_eq!(
        craft_review::state::load(d.path()).unwrap().driven,
        None,
        "the state as it was"
    );
    assert_eq!(
        unsaid(&"disk full"),
        "⚠️ the run's state could not be told which command drives it now (disk full); its resume lines may name an earlier one"
    );
}

/// A resumed review is told its command and root, with why the root is another, unless it is
/// only published (`--comment`), which runs no task; one whose state cannot be saved is warned
/// of in the words of [`unsaid`].
#[test]
fn a_publication_is_told_nothing_and_a_failed_save_is_warned_of() {
    let d = tempfile::tempdir().unwrap();
    let plugin = d.path().join("saved");
    std::fs::create_dir_all(plugin.join(".claude-plugin")).unwrap();
    std::fs::write(plugin.join(".claude-plugin/plugin.json"), "{}").unwrap();
    let run = d.path().join("run");
    std::fs::create_dir(&run).unwrap();
    review_in(&run, &plugin.display().to_string());
    let by = driven(&host(&["--backend", "pi"]), Path::new(REPO));
    let other = Path::new("/other/craft");
    let saved = (Some(plugin.as_path()), true);
    assert_eq!(resumed(Some(&run), true, (&by, other), saved), None);
    let kept = craft_review::state::load(&run).unwrap();
    assert_eq!((kept.driven, kept.notes.len()), (None, 0));
    assert_eq!(resumed(None, false, (&by, other), saved), None);
    assert_eq!(resumed(Some(&run), false, (&by, other), saved), None);
    let told = craft_review::state::load(&run).unwrap();
    assert_eq!(told.driven, Some(by.clone()));
    assert_eq!(told.context.craft_root.as_deref(), Some("/other/craft"));
    assert_eq!(told.notes, [root_note(other, Some(&plugin), true).unwrap()]);
    std::fs::create_dir(run.join("state.json.tmp")).unwrap();
    let warning = resumed(Some(&run), false, (&by, other), saved).unwrap();
    assert!(
        warning.starts_with(
            "⚠️ the run's state could not be told which command drives it now (writing "
        ),
        "{warning}"
    );
}

/// A resumed review's tasks start in the repository it recorded, which its resume reads; with no
/// run, or one whose state cannot be read, there is none.
#[test]
fn a_resumed_review_names_the_repository_its_tasks_start_in() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(review_repo(Some(d.path())), None);
    review_in(d.path(), "/p/craft");
    assert_eq!(review_repo(Some(d.path())), Some(PathBuf::from("/r")));
    assert_eq!(review_repo(None), None);
}

/// A review's start is told its host binary as given, which the start roots where its tasks
/// start; a stop names it rooted in the repository the run's state names — where the start rooted
/// it — else where craft started (realm @nick/craft, node #856).
#[test]
fn a_stop_names_the_host_bin_where_the_run_s_tasks_start() {
    let told = given(&host(&["--backend", "pi", "--host-bin", "bin/pi"]));
    assert_eq!(told.flags, [("--host-bin".to_owned(), "bin/pi".to_owned())]);
    if cfg!(windows) {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    review_in(d.path(), "/p/craft");
    let line = |run: &str, repo: &str| {
        format!(
            "this command again, `craft review run --backend pi --run '{run}' --host-bin '{repo}/bin/pi'`"
        )
    };
    let at = d.path().display().to_string();
    let here = Path::new("/h");
    assert_eq!(again(&told, &at, here), line(&at, "/r"));
    assert_eq!(again(&told, "/nowhere", here), line("/nowhere", "/h"));
}
