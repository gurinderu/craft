//! Refuse a start-only argument on resume, stdin read under `--delegate` and a start the audit
//! would refuse before asking the host; run agents in the recorded repository.
use std::num::NonZeroUsize;
use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::ValueEnum;
use craft_audit::step::StartOptions;

use super::RunArgs;
use crate::run::events::Sink;
use crate::run::host::Host;

pub(super) struct Prepared {
    pub(super) start: Option<StartOptions>,
    pub(super) resume: Option<PathBuf>,
    pub(super) repo: PathBuf,
    pub(super) root: PathBuf,
    pub(super) host: Host,
    pub(super) concurrency: NonZeroUsize,
    /// How this command is run again on its run.
    pub(super) driven: craft_step::stop::Driven,
}

pub(super) fn prepare(mut a: RunArgs, sink: &Sink) -> Result<Prepared> {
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
    // A resume runs in the plugin root its start saved, unless given another (realm @nick/craft,
    // node #855).
    let mut saved = None;
    let driven = crate::run::rerun::driven(&a.host);
    let (mut start, repo) = if let Some(dir) = &resume {
        let s = craft_audit::state::load(dir)?;
        saved = s.args.craft_root.map(PathBuf::from);
        (None, s.cwd)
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
        opts.args.driven = Some(driven.clone());
        let repo = craft_audit::step::check_start(&opts)?;
        (Some(opts), repo)
    };
    let (concurrency, host, root) = crate::run::ready(
        &a.host,
        (a.start.craft_root.as_deref(), saved.as_deref()),
        &repo,
        sink,
    )
    .map_err(anyhow::Error::msg)?;
    if let Some(s) = start.as_mut() {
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
        resume,
        repo,
        root,
        host,
        concurrency,
        driven,
    })
}
