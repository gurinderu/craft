//! `--engine-args`: the arguments a Claude Code Workflow engine was launched with, handed on by its
//! driver as one JSON object and judged here (realm @nick/craft, node #562;
//! `craft_step::claude::args`) — so the driver neither reads nor refuses them, and a refusal comes
//! once the binary is got. A command given them takes its engine's options from them in place of
//! its own flags, or refuses: one JSON line on stdout, `{"refused":[{why, class}]}`, the reasons on
//! stderr, exit 2 as every refused argument exits.

mod audit;
mod review;
mod triage;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use craft_step::claude::args::{self, Mode, Refusal};
use craft_store::js::Obj;
use serde_json::json;

pub(crate) use audit::{audit_resume, audit_start};
pub(crate) use review::{review_comment, review_gate, review_resume, review_start};
pub(crate) use triage::{triage_resume, triage_start};

/// A submit given the engine's arguments of the run it resumes: they are judged, and refused when
/// they ask for anything but resuming that run.
#[derive(Debug, clap::Args)]
pub struct Resumed<T: clap::Args> {
    #[command(flatten)]
    pub submit: T,
    /// The engine's arguments, a JSON object, as a file or `-` for stdin: refused unless they ask
    /// to resume this run (`run=`).
    #[arg(long, value_name = "FILE", requires = "resume")]
    pub engine_args: Option<PathBuf>,
}

/// The engine's arguments the file at `path` (`-`: stdin) holds, or why they are none.
fn read(path: &Path) -> Result<Result<Obj, Vec<Refusal>>> {
    let text = crate::steps::text_input(path).context("reading the engine's arguments")?;
    Ok(args::parse(&text).map_err(|r| vec![r]))
}

/// `run` when the engine's arguments were taken, else their refusal. A command given them
/// (`given`) whose run then refuses an argument — a value only the run can judge — prints that
/// refusal too, in the words of its `kind`, as the driver reads every refusal: one JSON line on
/// stdout. Any other exit is not a refusal to the driver (`integrations/shared/cli-step-args.mjs`).
pub(crate) fn judged(
    kind: &str,
    given: bool,
    taken: Result<(), Vec<Refusal>>,
    run: impl FnOnce() -> Result<ExitCode>,
) -> Result<ExitCode> {
    match taken {
        Err(refused) => refuse(&refused),
        Ok(()) => run().or_else(|e| {
            if given && crate::refuses_argument(&e) {
                printed(&[args::refused_value(kind, &format!("{e:#}"))])?;
            }
            Err(e)
        }),
    }
}

/// Each refusal's reason as one line that hides nothing ([`craft_review::plain::escaped_line`]):
/// a reason quotes what the caller gave — an argument's name or value —, which reaches neither the
/// driver nor a terminal as an escape, and cuts nothing that follows it.
fn plain(refused: &[Refusal]) -> Vec<Refusal> {
    refused
        .iter()
        .map(|r| Refusal {
            why: craft_review::plain::escaped_line(&r.why),
            class: r.class.clone(),
        })
        .collect()
}

/// The refusals as the driver reads them: one JSON line on stdout, each reason plain.
fn printed(refused: &[Refusal]) -> Result<()> {
    crate::printed::write_line(
        &mut std::io::stdout().lock(),
        &json!({ "refused": plain(refused) }),
    )
}

/// The refusal printed as the driver reads it, its reasons on stderr, and its exit.
fn refuse(refused: &[Refusal]) -> Result<ExitCode> {
    printed(refused)?;
    let refused = plain(refused);
    let why: Vec<&str> = refused.iter().map(|r| r.why.as_str()).collect();
    #[expect(
        clippy::print_stderr,
        reason = "a refusal's reasons, as every refused argument says them"
    )]
    {
        eprintln!("craft: {}", why.join(" "));
    }
    Ok(ExitCode::from(2))
}

/// `asked` when it is `mode`, the run it names when it is `run`; else the refusal, which says the
/// hand-off garbled them: the driver chose the command and its `--run` from those arguments.
fn holds(
    asked: Mode,
    mode: Mode,
    run: &str,
    given: Option<&Path>,
    engine: &str,
    command: &str,
) -> Result<(), Vec<Refusal>> {
    if asked != mode {
        return Err(vec![args::wrong_mode(engine, asked, command)]);
    }
    match given {
        Some(g) if Path::new(run) != g => Err(vec![args::other_run(engine, run, g, command)]),
        _ => Ok(()),
    }
}

/// `""` as no value, else `Some`.
fn given(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

/// The repository a command runs over: `""` the session's (`.`).
fn cwd(repo: &str) -> PathBuf {
    PathBuf::from(if repo.is_empty() { "." } else { repo })
}
