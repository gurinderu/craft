//! Antigravity CLI (`agy`) model catalog lookup and verified 3-tier derivation (realm
//! `@nick/craft`, node #1050): given a single anchor slug (`--models <slug>` or
//! `CRAFT_AGY_MODELS`), query `agy models` once per run and derive cheaper verified `sonnet`
//! (mid) and `haiku` (fast) tiers within the same family, falling back cleanly to the anchor
//! whenever a derived slug is absent or `agy models` cannot be read. Explicit `tier=model`
//! specs and omitted `--models` are never overridden.

mod tiers;

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use craft_review::plain;
use regex::Regex;

use super::host::Host;
use super::models::{ModelTable, TIERS};
#[cfg(test)]
use tiers::{derive_tiers, distinct_derived};

/// Matches `HostKind::Agy` model slugs (`args.rs`).
pub(super) const MODEL_RE: &str = r"^[a-zA-Z0-9][a-zA-Z0-9._:/-]{0,119}$";

static VALID_SLUG: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(MODEL_RE).ok());

/// How long `agy models` may run before tier derivation falls back to the anchor slug.
const LIST_TIMEOUT: Duration = Duration::from_secs(15);
const LIST_STDOUT_LIMIT: u64 = 1024 * 1024;
const LIST_POLL: Duration = Duration::from_millis(20);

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
    if trimmed.is_empty() || trimmed.ends_with("...") {
        return None;
    }
    let mut parts = trimmed.split_whitespace();
    let first = parts.next()?;
    if !re.is_match(first) {
        return None;
    }
    let has_rest = parts.next().is_some();
    let multi_space = trimmed
        .strip_prefix(first)
        .is_some_and(|tail| tail.starts_with("  "));
    let compound = first.contains(['-', '.', ':', '/', '_']);
    (!has_rest || had_tab || multi_space || compound).then(|| first.to_owned())
}

/// Run `<command> models` with a bounded timeout and output cap; `None` on failure or timeout.
fn list_models_within(command: &Path, repo: &Path, timeout: Duration) -> Option<Vec<String>> {
    let mut child = Command::new(command)
        .arg("models")
        .current_dir(repo)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _read = stdout.take(LIST_STDOUT_LIMIT).read_to_end(&mut buf);
        buf
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() >= timeout => {
                let _killed = child.kill();
                let _reaped = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(LIST_POLL),
            Err(_) => {
                let _killed = child.kill();
                let _reaped = child.wait();
                break None;
            }
        }
    };
    if !status.is_some_and(|s| ExitStatus::success(&s)) {
        return None;
    }
    let bytes = reader.join().ok()?;
    Some(parse_models(&String::from_utf8_lossy(&bytes)))
}

/// Resolve verified `agy` model tiers for a single bare `anchor` slug, querying `agy models` at
/// most once when `anchor` has derivable lower-tier candidates.
pub(super) fn resolve_tiers(host: &mut Host, anchor: &str, repo: &Path) {
    resolve_tiers_within(host, anchor, repo, LIST_TIMEOUT);
}

fn resolve_tiers_within(host: &mut Host, anchor: &str, repo: &Path, timeout: Duration) {
    if tiers::candidates(anchor).is_none() {
        return;
    }
    let Some(available) = list_models_within(&host.command, repo, timeout) else {
        return;
    };
    let table = tiers::derive_tiers(anchor, &available);
    let derived = tiers::distinct_derived(anchor, &table);
    host.models = table;
    host.derived_models = derived;
}

/// One-line summary of the resolved `agy` tier table for the run log.
pub(super) fn tiers_summary(models: &ModelTable) -> String {
    let pairs: Vec<String> = TIERS
        .iter()
        .filter_map(|t| models.get(*t).map(|m| format!("{t}={m}")))
        .collect();
    format!("agy model tiers: {}", pairs.join(", "))
}

#[cfg(test)]
#[path = "agy_tests.rs"]
mod tests;
