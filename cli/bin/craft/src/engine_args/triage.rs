//! The triage's commands given its engine's arguments: `start` takes its options from them;
//! `submit --resume` only has them judged.

use craft_step::claude::args::triage::{self as judge, Options};
use craft_step::claude::args::{Mode, Refusal};

use super::{holds, read};
use crate::triage::{StartCommand, SubmitArgs};

type Judged = anyhow::Result<Result<(), Vec<Refusal>>>;

fn options(
    path: &std::path::Path,
    mode: Mode,
    run: Option<&std::path::Path>,
    command: &str,
) -> anyhow::Result<Result<Options, Vec<Refusal>>> {
    Ok(read(path)?.and_then(|a| judge::read(&a)).and_then(|o| {
        holds(
            o.mode(),
            mode,
            &o.common.run,
            run,
            "triage-findings",
            command,
        )
        .map(|()| o)
    }))
}

/// `craft triage start --engine-args`: the start's options set from the engine's arguments.
pub(crate) fn triage_start(cmd: &mut StartCommand) -> Judged {
    let Some(path) = cmd.engine_args.clone() else {
        return Ok(Ok(()));
    };
    Ok(
        options(&path, Mode::Start, None, "craft triage start")?.map(|o| {
            let s = &mut cmd.start;
            s.repo = o.common.repo;
            s.report = o.report;
            s.pr = o.pr;
            s.base = o.base;
            s.pr_base = o.pr_base;
            s.prior_ledger_text = o.prior_ledger;
            s.prior_decisions_text = o.prior_decisions;
        }),
    )
}

/// `craft triage submit --resume --engine-args`: the engine's arguments judged, asking to resume
/// the run `--run` names.
pub(crate) fn triage_resume(s: &super::Resumed<SubmitArgs>) -> Judged {
    let Some(path) = &s.engine_args else {
        return Ok(Ok(()));
    };
    Ok(options(
        path,
        Mode::Resume,
        Some(&s.submit.run),
        "craft triage submit",
    )?
    .map(|_| ()))
}
