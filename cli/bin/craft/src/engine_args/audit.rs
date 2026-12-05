//! The audit's commands given its engine's arguments: `start` takes its options from them;
//! `submit --resume` only has them judged.

use std::num::{NonZeroU64, NonZeroUsize};

use craft_step::claude::args::audit::{self as judge, Options};
use craft_step::claude::args::{Mode, Refusal};

use super::{cwd, given, holds, read};
use crate::audit::{StartCommand, SubmitArgs};

type Judged = anyhow::Result<Result<(), Vec<Refusal>>>;

fn options(
    path: &std::path::Path,
    mode: Mode,
    run: Option<&std::path::Path>,
    command: &str,
) -> anyhow::Result<Result<Options, Vec<Refusal>>> {
    Ok(read(path)?
        .and_then(|a| judge::read(&a))
        .and_then(|o| holds(o.mode(), mode, &o.common.run, run, "audit", command).map(|()| o)))
}

/// `craft audit start --engine-args`: the start's options set from the engine's arguments.
pub(crate) fn audit_start(cmd: &mut StartCommand) -> Judged {
    let Some(path) = cmd.engine_args.clone() else {
        return Ok(Ok(()));
    };
    Ok(
        options(&path, Mode::Start, None, "craft audit start")?.map(|o| {
            let s = &mut cmd.start;
            s.cwd = cwd(&o.common.repo);
            s.path = o.paths;
            if let Some(n) = o.batch_bytes.and_then(NonZeroU64::new) {
                s.batch_bytes = n;
            }
            s.lens_agents = o
                .lens_agents
                .and_then(|n| usize::try_from(n).ok())
                .and_then(NonZeroUsize::new);
            s.no_gate = !o.gate;
            s.no_dimensions = !o.dimensions;
            s.prior_decisions_value = o.prior_decisions;
            s.no_recall = o.launch.recalled;
            s.recall_degraded = given(&o.launch.recall_degraded).filter(|_| o.launch.recalled);
        }),
    )
}

/// `craft audit submit --resume --engine-args`: the engine's arguments judged, asking to resume
/// the run `--run` names.
pub(crate) fn audit_resume(s: &super::Resumed<SubmitArgs>) -> Judged {
    let Some(path) = &s.engine_args else {
        return Ok(Ok(()));
    };
    Ok(options(
        path,
        Mode::Resume,
        Some(&s.submit.run),
        "craft audit submit",
    )?
    .map(|_| ()))
}
