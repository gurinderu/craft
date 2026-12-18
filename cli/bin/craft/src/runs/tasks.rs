//! `craft runs tasks`: one row per task of the runs the filters keep, read from each run's task
//! ledger (`craft_step::ledger`; realm @nick/craft, node #892) — its lens and round, the host and
//! the model, the changed files and lines it was given, the tokens its host said it spent, how it
//! ended, the findings it raised and how many of them settled confirmed. `--by-lens` sums the
//! rows into what a lens's price is fitted from. A run is reached through its record's `cliRun`,
//! or named with `--run`; a run whose directory has no ledger — every run before it — gives no
//! row, and a spend no host said stays unknown, never zero.

mod fit;
mod join;
mod row;
mod show;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use craft_store::filter::Filter;
use craft_store::read::{self, Skipped};

pub(crate) use row::Row;

/// A run directory to read, with what its record says of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) dir: PathBuf,
    /// Its newest record's file name; `None` for a run named by `--run`.
    pub(crate) record: Option<String>,
    /// The host its record names (`runtime`), for a task no host driver wrote an attempt of.
    pub(crate) runtime: Option<String>,
}

/// The runs the filters keep, each once by its directory, its newest record standing for it.
fn from_records(store: &Path, filter: &Filter, skipped: &mut Skipped) -> Result<Vec<Source>> {
    let mut by_dir: BTreeMap<PathBuf, (String, Source)> = BTreeMap::new();
    read::records(store, skipped, |name, r| {
        // Read as the retro reads it: one directory however its records spelled it (realm
        // @nick/craft, node #984).
        let dir = craft_store::parts::cli_run(&r).to_utf8_lossy();
        if dir.is_empty() || !filter.keeps(&r) {
            return;
        }
        let ts = r.text_units("ts").to_utf8_lossy();
        let runtime = Some(r.text_units("runtime").to_utf8_lossy()).filter(|s| !s.is_empty());
        let source = Source {
            dir: PathBuf::from(&dir),
            record: Some(name.to_owned()),
            runtime,
        };
        match by_dir.get(&source.dir) {
            Some((had, _)) if *had >= ts => {}
            _ => {
                by_dir.insert(source.dir.clone(), (ts, source));
            }
        }
    })
    .with_context(|| format!("reading {}", store.display()))?;
    let mut sources: Vec<(String, Source)> = by_dir.into_values().collect();
    sources.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(sources.into_iter().map(|(_, s)| s).collect())
}

/// The rows of every task of `sources`; a ledger that cannot be read, or its lines that do not
/// read, are passed over and counted in `skipped` by the ledger's path.
pub(crate) fn rows_of(sources: &[Source], skipped: &mut Skipped) -> Vec<Row> {
    let mut rows = Vec::new();
    for s in sources {
        let file = craft_step::ledger::file(&s.dir).display().to_string();
        match craft_step::ledger::read(&s.dir) {
            Ok(read) => {
                if read.skipped > 0 {
                    let why = format!("{} line(s) of its task ledger do not read", read.skipped);
                    skipped.records.push((file, why));
                }
                rows.extend(join::rows(s, &read.lines));
            }
            Err(e) => skipped.records.push((file, e.to_string())),
        }
    }
    rows
}

/// Prints the tasks of the runs the filters keep, or of `runs` when it names any; with `by_lens`,
/// their sums by lens, host and model.
///
/// # Errors
/// When the store cannot be read or the output written.
pub(crate) fn report(
    out: &mut dyn Write,
    store: &Path,
    (filter, runs): (&Filter, &[PathBuf]),
    (by_lens, json): (bool, bool),
    skipped: &mut Skipped,
) -> Result<()> {
    let sources = if runs.is_empty() {
        from_records(store, filter, skipped)?
    } else {
        runs.iter()
            .map(|d| Source {
                dir: d.clone(),
                ..Source::default()
            })
            .collect()
    };
    let rows = rows_of(&sources, skipped);
    if by_lens {
        show::fits(out, &fit::by_lens(&rows), json)?;
    } else {
        show::rows(out, &rows, json)?;
    }
    Ok(())
}

#[cfg(test)]
#[cfg(unix)]
mod spelled_tests;
#[cfg(test)]
mod tests;
