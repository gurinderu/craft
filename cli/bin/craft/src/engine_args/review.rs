//! The review's commands given its engine's arguments: `start` takes its options from them,
//! `gate` its repository and base, `comment` its pull request; `submit --resume` only has them
//! judged.

use craft_step::claude::args::review::{self as judge, Options};
use craft_step::claude::args::{Mode, Refusal};

use super::{cwd, given, holds, read};
use crate::steps::{Depth, GateArgs, StartCommand, SubmitArgs};

type Judged = anyhow::Result<Result<(), Vec<Refusal>>>;

/// The review's options from the arguments at `path`, when they ask for `mode` (over `run`).
fn options(
    path: &std::path::Path,
    mode: Mode,
    run: Option<&std::path::Path>,
    command: &str,
) -> anyhow::Result<Result<Options, Vec<Refusal>>> {
    Ok(read(path)?
        .and_then(|a| judge::read(&a).map_err(|r| vec![r]))
        .and_then(|o| holds(o.mode(), mode, &o.run, run, "review", command).map(|()| o)))
}

/// `craft review start --engine-args`: the start's options set from the engine's arguments.
pub(crate) fn review_start(cmd: &mut StartCommand) -> Judged {
    let Some(path) = cmd.engine_args.clone() else {
        return Ok(Ok(()));
    };
    Ok(options(&path, Mode::Start, None, "craft review start")?.map(|o| apply(&mut cmd.start, o)))
}

fn apply(s: &mut crate::steps::StartArgs, o: Options) {
    s.cwd = cwd(&o.repo);
    s.base = given(&o.base);
    s.depth = match o.depth.as_str() {
        "light" => Some(Depth::Light),
        "full" => Some(Depth::Full),
        _ => None,
    };
    s.fresh = o.fresh;
    s.delta = o.delta;
    if let Some(n) = o.full_every {
        s.full_every = n;
    }
    s.strict = o.strict;
    s.all_lenses = o.all_lenses;
    s.no_gate = !o.gate;
    s.gate_from = given(&o.gate_from).map(Into::into);
    s.prior_decisions_read = o.prior_decisions.map(Ok);
    s.extra_lenses = given(&o.extra_lenses);
    s.unit_scope = o.unit_scope;
    s.path = given(&o.path);
    s.comment = o.comment;
    s.optional = given(&o.launch.optional);
    s.nested = !o.launch.via.is_empty();
    s.via = given(&o.launch.via);
    s.no_recall = o.launch.recalled;
    s.recall_degraded = given(&o.launch.recall_degraded).filter(|_| o.launch.recalled);
    s.pr = o.pr;
}

/// `craft review gate --engine-args`: the repository and base from the engine's arguments.
pub(crate) fn review_gate(a: &mut GateArgs) -> Judged {
    let Some(path) = a.engine_args.clone() else {
        return Ok(Ok(()));
    };
    Ok(
        options(&path, Mode::Gate, None, "craft review gate")?.map(|o| {
            a.cwd = cwd(&o.repo);
            a.base = given(&o.base);
        }),
    )
}

/// `craft review comment --engine-args`: the pull request from the engine's arguments, which must
/// name the run `--run` names.
pub(crate) fn review_comment(c: &mut crate::comment::CommentCommand) -> Judged {
    let Some(path) = c.engine_args.clone() else {
        return Ok(Ok(()));
    };
    let run = c.comment.run.clone();
    Ok(
        options(&path, Mode::Comment, Some(&run), "craft review comment")?.map(|o| {
            c.comment.pr = o.pr;
        }),
    )
}

/// `craft review submit --resume --engine-args`: the engine's arguments judged, asking to resume
/// the run `--run` names.
pub(crate) fn review_resume(s: &super::Resumed<SubmitArgs>) -> Judged {
    let Some(path) = &s.engine_args else {
        return Ok(Ok(()));
    };
    Ok(options(
        path,
        Mode::Resume,
        Some(&s.submit.run),
        "craft review submit",
    )?
    .map(|_| ()))
}
