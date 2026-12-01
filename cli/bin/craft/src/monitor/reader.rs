//! Join executions and stored records by run identity, never by their display label.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Result;
use craft_store::monitor::Snapshot;
use craft_tui::dashboard::{Mode, Overview};
use serde::Serialize;

use super::{Selection, history, nodes};

#[derive(Debug, Clone, Serialize)]
pub(super) struct Run {
    pub key: String,
    pub repo: String,
    pub kind: String,
    pub backend: String,
    pub status: String,
    pub verdict: Option<String>,
    pub started_ms: u64,
    pub live: bool,
    pub executions: Vec<Snapshot>,
    pub record: Option<history::Record>,
}

impl Run {
    pub(super) fn keeps(&self, mode: Mode) -> bool {
        match mode {
            Mode::Active => self.live,
            Mode::History => !self.live,
            Mode::All => true,
        }
    }
}

pub(super) struct Data {
    pub runs: Vec<Run>,
    pub warnings: Vec<String>,
    pub note: String,
}

impl Data {
    pub fn overview(&self) -> Overview {
        Overview {
            projects: nodes::projects(&self.runs),
            warnings: self.warnings.clone(),
            history_note: self.note.clone(),
        }
    }
}

pub(super) struct Reader {
    store: PathBuf,
    selection: Selection,
    history: history::Cache,
}

impl Reader {
    pub fn new(store: PathBuf, selection: Selection) -> Self {
        Self {
            store,
            selection,
            history: history::Cache::default(),
        }
    }

    pub fn load(&mut self) -> Result<Data> {
        self.page(0)
    }

    pub fn page(&mut self, page: usize) -> Result<Data> {
        let (observed, mut warnings) = craft_store::monitor::read(&self.store)?;
        let mut grouped = BTreeMap::<String, Run>::new();
        for mut row in observed {
            let s = &mut row.snapshot;
            s.status = row.status;
            let key = s
                .run
                .as_deref()
                .map_or_else(|| format!("execution:{}", s.id), run_key);
            let live = matches!(s.status.as_str(), "running" | "starting" | "unknown");
            let run = grouped.entry(key.clone()).or_insert_with(|| Run {
                key,
                repo: s.repo.clone(),
                kind: s.kind.clone(),
                backend: s.backend.clone(),
                status: s.status.clone(),
                verdict: s.verdict.clone(),
                started_ms: s.started_ms,
                live: false,
                executions: Vec::new(),
                record: None,
            });
            run.live |= live;
            if s.started_ms >= run.started_ms {
                run.status.clone_from(&s.status);
                run.verdict.clone_from(&s.verdict);
                run.backend.clone_from(&s.backend);
                run.started_ms = s.started_ms;
            }
            run.executions.push(row.snapshot);
        }
        self.history
            .merge(&self.store, &mut grouped, &mut warnings)?;
        let mut runs: Vec<_> = grouped
            .into_values()
            .filter(|r| {
                self.selection
                    .project
                    .as_ref()
                    .is_none_or(|p| r.repo.contains(p))
            })
            .collect();
        runs.sort_by(|a, b| {
            b.live
                .cmp(&a.live)
                .then(b.started_ms.cmp(&a.started_ms))
                .then(a.key.cmp(&b.key))
        });
        let total = runs.iter().filter(|r| !r.live).count();
        let offset = self
            .selection
            .offset
            .saturating_add(page.saturating_mul(self.selection.limit as usize));
        let mut history = 0;
        runs.retain(|r| {
            if r.live {
                return true;
            }
            let keep = history >= offset && history - offset < self.selection.limit as usize;
            history += 1;
            keep
        });
        for r in &mut runs {
            r.executions.sort_by_key(|s| s.started_ms);
        }
        let shown = runs.iter().filter(|r| !r.live).count();
        let note = format!(
            "{shown} of {total} historical runs · offset {offset} · [] pages in TUI; --limit / --offset in tree"
        );
        Ok(Data {
            runs,
            warnings,
            note,
        })
    }
}

pub(super) fn run_key(path: &str) -> String {
    // The publisher canonicalizes before persisting; a deleted working directory keeps that key.
    format!("run:{path}")
}
