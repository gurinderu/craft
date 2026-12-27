//! The command a run `craft <kind> run` drives is resumed by, as its answer, report and state name
//! it, and the plugin root a resume runs its tasks in (realm @nick/craft, nodes #855, #856).

use std::path::{Path, PathBuf};

use clap::ValueEnum;
use craft_review::prompts::plugin_root_at;
use craft_step::stop::{Driven, HOST_BIN};

use super::HostArgs;

/// The plugin root a resumed run saved, as a resume takes it: an empty one is none, never the
/// directory craft runs in (realm @nick/craft, node #855).
pub(super) fn saved_root(saved: Option<&str>) -> Option<PathBuf> {
    saved.filter(|r| !r.is_empty()).map(PathBuf::from)
}

/// The plugin root the review in `run`, when one is resumed, saved at its start; none when its
/// state cannot be read, which its first step refuses in its own words.
pub(super) fn review_root(run: Option<&Path>) -> Option<PathBuf> {
    let state = craft_review::state::load(run?).ok()?;
    saved_root(state.context.craft_root.as_deref())
}

/// The repository the review in `run`, when one is resumed, recorded: its tasks start there
/// (drive.rs), whichever directory the resume is started in; none when its state cannot be read.
pub(super) fn review_repo(run: Option<&Path>) -> Option<PathBuf> {
    let state = craft_review::state::load(run?).ok()?;
    Some(PathBuf::from(state.context.repo))
}

/// What a resume notes in its run when it runs its tasks in another plugin root than the one its
/// start `saved`: which, and why — one `given` (`--craft-root`, `CRAFT_ROOT`), or the saved one no
/// longer a plugin root, or one without the review's skills; `None` when it runs in the saved one,
/// or the run saved none.
pub(super) fn root_note(root: &Path, saved: Option<&Path>, given: bool) -> Option<String> {
    let saved = saved?;
    let held = plugin_root_at(saved);
    if held.as_deref() == Some(root) {
        return None;
    }
    let why = if given {
        "another was named (--craft-root or CRAFT_ROOT)"
    } else if held.is_some() {
        "it holds none of the review's skills"
    } else {
        "it is no longer a craft plugin root"
    };
    Some(format!(
        "this resume ran its tasks in the craft plugin root {}, not {} its start saved: {why}",
        root.display(),
        saved.display()
    ))
}

/// What a resume says when its run's state could not be told that this command drives it: the
/// step that follows says its own failure to save, as it did before.
pub(super) fn unsaid(why: &dyn std::fmt::Display) -> String {
    format!(
        "⚠️ the run's state could not be told which command drives it now ({why}); its resume lines may name an earlier one"
    )
}

/// The review in `dir` told, before any step, that `driven` drives it now, in the plugin `root` —
/// so its report, its steps and this command's answer name one resume, the latest driver's, and
/// the prompts it renders from here on name the skills under the root its tasks run in, as a
/// triage's and an audit's resume do — with `note` among its notes (realm @nick/craft, nodes #855,
/// #856). A state this binary cannot read is left for the step, which refuses it in its own words
/// and files what it kept.
fn redriven(dir: &Path, driven: &Driven, root: &Path, note: &[String]) -> Result<(), String> {
    let Ok(mut state) = craft_review::state::load(dir) else {
        return Ok(());
    };
    state.driven = Some(driven.clone());
    state.context.craft_root = Some(root.display().to_string());
    craft_step::take::note(&mut state.notes, note);
    craft_review::state::save(dir, &state).map_err(|e| e.to_string())
}

/// What the review a `craft review run --run` resumes is told before any step ([`redriven`]): the
/// command `driven`, the plugin `root` its tasks run in and, when that is not the one its start
/// `saved`, why ([`root_note`]; `given`: one was named); the warning its driver logs when the state
/// could not be saved. A publication (`comment`) runs no task, so its run keeps the command and
/// the root that drove it, and no note of a root it ran nothing in.
pub(super) fn resumed(
    run: Option<&Path>,
    comment: bool,
    (driven, root): (&Driven, &Path),
    (saved, given): (Option<&Path>, bool),
) -> Option<String> {
    let dir = run.filter(|_| !comment)?;
    let note = root_note(root, saved, given);
    redriven(dir, driven, root, note.as_slice())
        .err()
        .map(|why| unsaid(&why))
}

/// What a review's resume (`resume`) tells its run before its step, under the run's lock
/// ([`super::lock::submitting_told`]; realm @nick/craft, node #947): [`resumed`], its warning said
/// to `sink`; `None` for a start.
pub(super) fn told<'a>(
    resume: bool,
    comment: bool,
    (driven, root): (&'a Driven, &'a Path),
    saved: (Option<&'a Path>, bool),
    sink: &'a super::events::Sink,
) -> Option<super::lock::Told<'a>> {
    resume.then(|| -> super::lock::Told<'a> {
        Box::new(move |dir: &Path| {
            if let Some(warning) = resumed(Some(dir), comment, (driven, root), saved) {
                sink.log(&warning);
            }
        })
    })
}

/// How a run this command drives is resumed: its backend and each flag shaping how its tasks run
/// that the resume reads from its arguments alone, its host binary rooted in `repo`, the absolute
/// directory the run's tasks are started in ([`Driven::rooted`]; realm @nick/craft, nodes #855,
/// #856).
pub(super) fn driven(args: &HostArgs, repo: &Path) -> Driven {
    given(args).rooted(repo)
}

/// [`driven`] with every flag as given, its host binary not yet rooted: what a review's start is
/// told, which roots it where only the start knows its tasks start — `--pr` may lay craft's own
/// worktree. A delegated run's resume is its host tool's, which gives its own.
pub(super) fn given(args: &HostArgs) -> Driven {
    let backend = args
        .backend
        .to_possible_value()
        .map_or_default(|v| v.get_name().to_owned());
    if args.delegate {
        return Driven {
            backend,
            ..Driven::default()
        };
    }
    let flags = [
        ("--models", args.models.clone()),
        ("--thinking", args.thinking.clone()),
        (
            HOST_BIN,
            args.host_bin.as_deref().map(|p| p.display().to_string()),
        ),
        ("--concurrency", args.concurrency.map(|n| n.to_string())),
    ]
    .into_iter()
    .filter_map(|(flag, value)| Some((flag.to_owned(), value?)))
    .collect();
    let switches = args
        .no_preflight
        .then(|| "--no-preflight".to_owned())
        .into_iter()
        .collect();
    Driven {
        backend,
        flags,
        switches,
    }
}

/// How a stop says to resume the review in `run`: this command again, `given` ([`given`]) rooted in
/// the repository its state names — where its tasks start, as its start rooted it — else `here`.
pub(super) fn again(given: &Driven, run: &str, here: &Path) -> String {
    let repo = review_repo(Some(Path::new(run)));
    let driven = given.clone().rooted(repo.as_deref().unwrap_or(here));
    format!(
        "this command again, `{}`",
        driven.command("review", Path::new(run))
    )
}

#[cfg(test)]
#[path = "rerun_tests.rs"]
mod tests;
