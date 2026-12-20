//! Refuse a start-only argument on resume, stdin read under `--delegate` and a start the audit
//! would refuse before asking the host; run agents in the recorded repository.
use std::num::NonZeroUsize;
use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::ValueEnum;
use craft_audit::step::StartOptions;

use super::RunArgs;
use crate::run::ReadyError;
use crate::run::events::Sink;
use crate::run::host::Host;

pub(super) struct Options {
    args: RunArgs,
    start: Option<StartOptions>,
    resumed: Option<craft_audit::state::AuditState>,
    resume: Option<PathBuf>,
    repo: PathBuf,
}

pub(super) struct Prepared {
    pub(super) start: Option<StartOptions>,
    /// What a resume tells its run before its step.
    pub(super) told: Option<craft_step::stop::Told>,
    pub(super) resume: Option<PathBuf>,
    pub(super) repo: PathBuf,
    pub(super) root: PathBuf,
    pub(super) host: Host,
    pub(super) concurrency: NonZeroUsize,
    /// How this command is run again on its run.
    pub(super) driven: craft_step::stop::Driven,
}

/// Validates arguments and reads any stdin input before signal handlers are installed or any host
/// subprocess is spawned (realm @nick/craft, node #737).
pub(super) fn start_options(mut a: RunArgs) -> Result<Options> {
    // A delegated run's stdin is the caller's reply channel, held open: read to its end, it
    // never returns.
    if a.host.delegate
        && a.start
            .prior_decisions
            .as_deref()
            .is_some_and(|p| p.as_os_str() == "-")
    {
        bail!("--delegate cannot share stdin with --prior-decisions (-)");
    }
    let resume = a.run.as_deref().map(std::path::absolute).transpose()?;
    let (start, resumed, repo) = if let Some(dir) = &resume {
        let s = craft_audit::state::load(dir)?;
        let repo = s.cwd.clone();
        (None, Some(s), repo)
    } else {
        a.start
            .record
            .get_or_insert_with(|| env!("CARGO_PKG_VERSION").to_owned());
        let mut opts = crate::audit::options(&a.start)?;
        opts.args.runtime = a
            .host
            .backend
            .to_possible_value()
            .map(|v| v.get_name().to_owned());
        let repo = craft_audit::step::check_start(&opts)?;
        (Some(opts), None, repo)
    };
    Ok(Options {
        args: a,
        start,
        resumed,
        resume,
        repo,
    })
}

/// Prepares the host (including any ephemeral OpenCode 2.x server or `agy models` lookup) under
/// the installed stop watch.
pub(super) async fn host(
    opts: Options,
    sink: &Sink,
    stop: &tokio::sync::watch::Receiver<Option<u8>>,
) -> Result<Prepared, ReadyError> {
    let Options {
        args: a,
        mut start,
        resumed,
        resume,
        repo,
    } = opts;
    // The host's tasks start in `repo`, which a relative `--host-bin` is found in.
    let driven = crate::run::rerun::driven(&a.host, &repo);
    // A resume runs in the plugin root its start saved, unless given another, which its submit
    // binds the tasks against (realm @nick/craft, nodes #714, #855).
    let saved =
        crate::run::rerun::saved_root(resumed.as_ref().and_then(|s| s.args.craft_root.as_deref()));
    let given = a.start.craft_root.as_deref();
    let (concurrency, host, root) = crate::run::ready(
        &a.host,
        (given, saved.as_deref()),
        &repo,
        sink,
        (&crate::run::models::OPUS_SONNET, stop),
    )
    .await?;
    if let Some(code) = *stop.borrow() {
        host.shutdown_server().await;
        return Err(ReadyError::Signalled(code));
    }
    let gave = a.start.no_recall || a.start.prior_decisions.is_some();
    let unreachable = match &resumed {
        None => crate::run::pinned::refusal_in(&host, &repo, gave),
        Some(s) => {
            let saved = crate::run::pinned::resumed::audit(s);
            crate::run::pinned::resumed::resume_refusal_in(&host, &repo, saved)
        }
    };
    if let Some(why) = unreachable {
        host.shutdown_server().await;
        return Err(ReadyError::Refused(why));
    }
    // Before any step, this command drives the run: its resume lines name it (node #856) — told
    // by the resume's step, under the run's lock (node #947).
    let told = resume.as_ref().map(|_| craft_step::stop::Told {
        note: crate::run::rerun::root_note(&root, saved.as_deref(), given.is_some()),
        driven: driven.clone(),
        // The submit binds a moved installation itself, from the root it is given.
        craft_root: None,
    });
    if let Some(s) = start.as_mut() {
        s.args.driven = Some(driven.clone());
        // The prompts name the skills under the root the host's tasks are told.
        s.args.craft_root = Some(root.display().to_string());
        if let Some(record) = s.args.record.as_mut()
            && a.start.record_root.is_none()
        {
            record.root = root.display().to_string();
        }
    }
    Ok(Prepared {
        start,
        told,
        resume,
        repo,
        root,
        host,
        concurrency,
        driven,
    })
}
