//! Refuse a new source on resume before asking the host; run agents in the recorded repository.
use std::num::NonZeroUsize;
use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::ValueEnum;
use craft_triage::step::StartOptions;

use super::RunArgs;
use crate::run::events::Sink;
use crate::run::host::Host;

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
    /// The stop signal receiver installed once stdin has been read and before host readiness.
    pub(super) stop: tokio::sync::watch::Receiver<Option<u8>>,
}

pub(super) enum Outcome {
    Ready(Box<Prepared>),
    Stopped(u8),
}

pub(super) async fn prepare(mut a: RunArgs, sink: &Sink) -> Result<Outcome> {
    if a.host.delegate
        && [&a.start.prior_ledger, &a.start.prior_decisions]
            .iter()
            .any(|p| p.as_deref().is_some_and(|p| p.as_os_str() == "-"))
    {
        bail!("--delegate cannot share stdin with --prior-ledger or --prior-decisions (-)");
    }
    let resume = a.run.as_deref().map(std::path::absolute).transpose()?;
    let (mut start, resumed, repo) = if let Some(dir) = &resume {
        let s = craft_triage::state::load(dir)?;
        let repo = s.cwd.clone();
        (None, Some(s), repo)
    } else {
        if !a.start.report.is_empty() {
            a.start.report = std::path::absolute(&a.start.report)?.display().to_string();
        }
        a.start
            .record
            .get_or_insert_with(|| env!("CARGO_PKG_VERSION").to_owned());
        let mut opts = crate::triage::options(&a.start)?;
        opts.args.runtime = a
            .host
            .backend
            .to_possible_value()
            .map(|v| v.get_name().to_owned());
        let repo = craft_triage::step::check_start(&opts)?;
        (Some(opts), None, repo)
    };
    // Any stdin input (`--prior-ledger -`, `--prior-decisions -`) was read above with default
    // signal disposition (realm @nick/craft, nodes #735, #737); install the stop handler before
    // host readiness (`agy models`).
    let stop = super::super::stopping();
    // The host's tasks start in `repo`, which a relative `--host-bin` is found in.
    let driven = crate::run::rerun::driven(&a.host, &repo);
    // A resume runs in the plugin root its tasks last ran in, unless given another; an empty or
    // missing one is none (realm @nick/craft, node #855).
    let saved =
        crate::run::rerun::saved_root(resumed.as_ref().and_then(|s| s.args.craft_root.as_deref()));
    let given = a.craft_root.as_deref();
    let ready = super::super::ready(
        &a.host,
        (given, saved.as_deref()),
        &repo,
        sink,
        (&crate::run::models::OPUS_SONNET, Some(&stop)),
    )
    .await;
    if let Some(code) = *stop.borrow() {
        return Ok(Outcome::Stopped(code));
    }
    let (concurrency, host, root) = ready.map_err(anyhow::Error::msg)?;
    let gave = a.start.no_recall || a.start.prior_decisions.is_some();
    let unreachable = match &resumed {
        None => crate::run::pinned::refusal_in(&host, &repo, gave),
        Some(s) => {
            let saved = crate::run::pinned::resumed::triage(s);
            crate::run::pinned::resumed::resume_refusal_in(&host, &repo, saved)
        }
    };
    if let Some(why) = unreachable {
        bail!("{why}");
    }
    let here = Some(root.display().to_string());
    // Before any step, this command drives the run: its resume lines name it (node #856) — told
    // by the resume's step, under the run's lock (node #947).
    let told = resume.as_ref().map(|_| craft_step::stop::Told {
        note: crate::run::rerun::root_note(&root, saved.as_deref(), given.is_some()),
        driven: driven.clone(),
        craft_root: here.clone(),
    });
    if let Some(s) = start.as_mut() {
        s.args.driven = Some(driven.clone());
        s.args.craft_root = here;
        if let Some(record) = s.args.record.as_mut()
            && a.start.record_root.is_none()
        {
            record.root = root.display().to_string();
        }
    }
    Ok(Outcome::Ready(Box::new(Prepared {
        start,
        told,
        resume,
        repo,
        root,
        host,
        concurrency,
        driven,
        stop,
    })))
}
