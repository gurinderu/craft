//! A run with a directory filed from it: the review by its own filing, which keeps its segments'
//! records in step; a triage or an audit from what its state kept at its start — the repository,
//! the craft release, the plugin root, the session and the run's identity —, as one record of the
//! stop its state stands at, so the same stop filed again lands once (realm @nick/craft, #684).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use craft_review::filing::Writer;
use craft_step::unfinished::{INCOMPLETE, Unfinished, record};
use craft_store::identity::{run_identity, stop_identity};
use serde_json::Value;

use super::Kind;
use super::send::{Sending, said, sent};

/// What a triage's or an audit's state kept for its record.
struct Kept {
    cwd: PathBuf,
    craft_version: String,
    runtime: Option<String>,
    /// The plugin root, the session and the identity; `None` when it files no record.
    record: Option<(String, String, String)>,
    done: bool,
    /// It kept its own record filed, its finished state not saved after it.
    landed: bool,
    /// What its own record files under, which the INCOMPLETE record must not stand beside.
    own: Option<String>,
}

fn kept(kind: Kind, dir: &Path) -> Result<Kept> {
    Ok(match kind {
        Kind::Triage => {
            let s = craft_triage::state::load(dir)?;
            Kept {
                done: s.phase == craft_triage::run::Phase::Done,
                landed: craft_triage::step::landed(dir, &s),
                own: craft_triage::step::own_identity(dir, &s),
                record: s.args.record.map(|r| (r.root, r.session, r.id)),
                cwd: s.cwd,
                craft_version: s.args.craft_version,
                runtime: s.args.runtime,
            }
        }
        Kind::Audit => {
            let s = craft_audit::state::load(dir)?;
            Kept {
                done: s.phase == craft_audit::state::Phase::Done,
                landed: craft_audit::step::landed(dir, &s),
                own: craft_audit::step::own_identity(dir, &s),
                record: s.args.record.map(|r| (r.root, r.session, r.id)),
                cwd: s.cwd,
                craft_version: s.args.craft_version,
                runtime: s.args.runtime,
            }
        }
        Kind::Review => bail!("a review files its own way"),
    })
}

/// What filing the stopped review in `dir` did: its record — filed, or why none was — and, in its
/// own `unlinked` field apart from telemetry `lost`, a round link that could not be left, so no
/// driver reports a round-link failure as lost telemetry (realm @nick/craft, node #982).
fn review_filed(dir: &Path, not_run: &[String], w: &dyn Writer) -> Value {
    let lines: Vec<&str> = not_run.iter().map(String::as_str).collect();
    let apart = craft_review::filing::unfinished_apart(dir, &lines, w);
    let mut answer = match apart.record {
        Some(record) => said(record.is_empty(), "", &record, ""),
        None if craft_review::filing::stands_aside(dir) => {
            said(false, "", &[], craft_review::filing::SET_ASIDE)
        }
        None => said(
            false,
            "",
            &[],
            "the run files no record, or its record was filed already",
        ),
    };
    if let (Some(unlinked), Some(o)) = (apart.unlinked, answer.as_object_mut()) {
        o.insert("unlinked".into(), serde_json::json!(unlinked));
    }
    answer
}

/// Files the record of the run in `dir`, `not_run` saying why it stopped.
///
/// # Errors
/// When `dir` holds no run's state, or its state cannot be read.
pub(crate) fn filed(
    kind: Kind,
    dir: &Path,
    not_run: &[String],
    tokens: Option<u64>,
    w: &dyn Writer,
) -> Result<Value> {
    let state = dir.join("state.json");
    let bytes = std::fs::read(&state)
        .with_context(|| format!("{} holds no run (no state.json)", dir.display()))?;
    if kind == Kind::Review {
        return Ok(review_filed(dir, not_run, w));
    }
    let k = kept(kind, dir)?;
    let Some((root, session, id)) = k.record.filter(|_| !k.done && !k.landed) else {
        let why = if k.done {
            "the binary finished the run: it files the run's record itself"
        } else if k.landed {
            super::send::FILED_ALREADY
        } else {
            "the run was started without --record: it files no record"
        };
        return Ok(said(false, "", &[], why));
    };
    let mut rec = record(&Unfinished {
        engine: kind.engine(),
        craft_version: &k.craft_version,
        runtime: k.runtime.as_deref().unwrap_or("claude-code"),
        verdict: INCOMPLETE,
        not_run,
        output_tokens: tokens,
        via: None,
        driver: None,
    });
    // Its run directory, named as the run's own record names it, so retro prices the stop from
    // that directory's task ledger (realm @nick/craft, node #966).
    if let Some(fields) = rec.as_object_mut() {
        fields.insert(
            "cliRun".into(),
            Value::String(craft_store::monitor::path_name(dir)),
        );
    }
    // The stop as the run stands, a recovery's mark aside: one marked since files no second record.
    let identity = stop_identity(
        &run_identity(&id, dir),
        &craft_step::recovered::unmarked(&bytes),
    );
    let at = Sending {
        run: dir,
        repo: &k.cwd,
        root: &root,
        session: &session,
        identity: &identity,
        unless: k.own.as_deref().unwrap_or_default(),
    };
    Ok(sent(&at, &rec, w))
}
