//! Antigravity CLI (`agy`) model catalog lookup and verified 3-tier derivation (realm
//! `@nick/craft`, node #1050): given a single anchor slug (`--models <slug>` or
//! `CRAFT_AGY_MODELS`), query `agy models` once per run and derive cheaper verified `sonnet`
//! (mid) and `haiku` (fast) tiers within the same family. On catalog lookup, absent siblings
//! fall back monotonically (`haiku` -> `sonnet` -> anchor), and any `agy models` failure or
//! timeout leaves all tiers on the anchor; preflight then probes each distinct derived slug
//! used by the command and stops the run if the provider refuses one. Explicit `tier=model`
//! specs and omitted `--models` are never overridden.

mod tiers;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use craft_review::plain;
use regex::Regex;
use tokio::sync::watch;

use super::host::Host;
use super::models::{ModelTable, TIERS};
#[cfg(test)]
use tiers::{derive_tiers, distinct_derived};

/// Matches `HostKind::Agy` model slugs (`args.rs`).
pub(super) const MODEL_RE: &str = r"^[a-zA-Z0-9][a-zA-Z0-9._:/-]{0,119}$";

static VALID_SLUG: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(MODEL_RE).ok());

/// How long `agy models` may run before tier derivation falls back to the anchor slug.
const LIST_TIMEOUT: Duration = Duration::from_secs(15);
const LIST_STDOUT_LIMIT: usize = 1024 * 1024;

/// Parse the slug column from `agy models` output, resilient to ANSI escapes, `\r` spinner
/// frames, blank lines, progress messages and extra display-name columns.
pub(super) fn parse_models(raw: &str) -> Vec<String> {
    let Some(re) = VALID_SLUG.as_ref() else {
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    let mut slugs = Vec::new();
    for line in raw.split('\n') {
        if let Some(slug) = slug_in_line(line, re)
            && seen.insert(slug.clone())
        {
            slugs.push(slug);
        }
    }
    slugs
}

/// The model slug in one line of `agy models`, after resolving `\r` spinner frames and ANSI
/// escapes; `None` for blank or status/spinner lines.
fn slug_in_line(line: &str, re: &Regex) -> Option<String> {
    let frame = line
        .split('\r')
        .rfind(|f| !plain::plain(f).trim().is_empty())?;
    let had_tab = frame.contains('\t');
    let clean = plain::plain(&frame.replace('\t', "  "));
    let trimmed = clean.trim();
    let mut parts = trimmed.split_whitespace();
    let first = parts.next()?;
    if first.ends_with("...") || !re.is_match(first) {
        return None;
    }
    let has_rest = parts.next().is_some();
    let multi_space = trimmed
        .strip_prefix(first)
        .is_some_and(|tail| tail.starts_with("  "));
    let tabular = had_tab || multi_space;
    if !tabular && trimmed.ends_with("...") {
        return None;
    }
    let compound = first.contains(['-', '.', ':', '/', '_']);
    (!has_rest || tabular || compound).then(|| first.to_owned())
}

/// Run `<command> models` under process-group isolation with a shared timeout and output cap;
/// `None` on failure, timeout, overflow or stopping signal.
async fn list_models_within(
    command: &Path,
    repo: &Path,
    timeout: Duration,
    stdout_limit: usize,
    stop: Option<&watch::Receiver<Option<u8>>>,
) -> Option<Vec<String>> {
    let query = craft_agent::agy::models_output(command, repo, timeout, stdout_limit);
    let raw = match stop {
        Some(rx) => {
            let mut rx = rx.clone();
            let stopped = async move {
                // A sender gone without a signal never stops the lookup.
                if rx.wait_for(Option::is_some).await.is_err() {
                    std::future::pending::<()>().await;
                }
            };
            tokio::select! {
                biased;
                () = stopped => return None,
                out = query => out?,
            }
        }
        None => query.await?,
    };
    Some(parse_models(&raw))
}

/// Resolve verified `agy` model tiers for a single bare `anchor` slug, querying `agy models` at
/// most once when `anchor` has derivable lower-tier candidates among `used_tiers`.
pub(super) async fn resolve_tiers(
    host: &mut Host,
    anchor: &str,
    repo: &Path,
    used_tiers: &[&str],
    stop: Option<&watch::Receiver<Option<u8>>>,
) {
    resolve_tiers_within(host, anchor, repo, used_tiers, LIST_TIMEOUT, stop).await;
}

async fn resolve_tiers_within(
    host: &mut Host,
    anchor: &str,
    repo: &Path,
    used_tiers: &[&str],
    timeout: Duration,
    stop: Option<&watch::Receiver<Option<u8>>>,
) {
    if !tiers::has_candidates(anchor, used_tiers) {
        return;
    }
    let Some(available) =
        list_models_within(&host.command, repo, timeout, LIST_STDOUT_LIMIT, stop).await
    else {
        return;
    };
    let mut table = tiers::derive_tiers(anchor, &available);
    for tier in TIERS {
        if !used_tiers.contains(&tier) {
            table.insert(tier.to_owned(), anchor.to_owned());
        }
    }
    let derived = tiers::distinct_derived(anchor, &table, used_tiers);
    host.models = table;
    host.derived_models = derived;
}

/// One-line summary of the resolved `agy` tier table for the run log.
pub(super) fn tiers_summary(models: &ModelTable, used_tiers: &[&str]) -> String {
    let pairs: Vec<String> = used_tiers
        .iter()
        .filter_map(|t| models.get(*t).map(|m| format!("{t}={m}")))
        .collect();
    format!("agy model tiers: {}", pairs.join(", "))
}

#[cfg(test)]
#[path = "agy_tests.rs"]
mod tests;
