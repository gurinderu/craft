//! Cache small history summaries; do not keep full ledgers in the interactive reader.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use anyhow::Result;
use craft_store::monitor::path_name;
use craft_store::{js::Obj, read, retro, time};
use serde::Serialize;

use super::reader::{Run, run_key};

#[derive(Debug, Clone, Serialize)]
pub(super) struct Record {
    pub file: String,
    pub ts: String,
    pub run: Option<String>,
    pub project: String,
    pub kind: String,
    pub backend: String,
    pub verdict: Option<String>,
}

type Stamp = (Option<SystemTime>, u64);
#[derive(Default)]
pub(super) struct Cache(BTreeMap<String, (Stamp, Option<Record>)>);

impl Cache {
    pub fn merge(
        &mut self,
        store: &Path,
        runs: &mut BTreeMap<String, Run>,
        warnings: &mut Vec<String>,
    ) -> Result<()> {
        let names = match read::record_names(store) {
            Ok(names) => names,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        self.0.retain(|name, _| names.binary_search(name).is_ok());
        for name in names {
            let meta = std::fs::metadata(store.join(&name))?;
            let stamp = (meta.modified().ok(), meta.len());
            if self.0.get(&name).is_none_or(|(s, _)| *s != stamp) {
                match read::record(store, &name)
                    .map_err(anyhow::Error::msg)
                    .and_then(|r| summary(&name, &r))
                {
                    Ok(record) => {
                        self.0.insert(name.clone(), (stamp, record));
                    }
                    Err(e) => {
                        warnings.push(format!("{name}: {e}"));
                        self.0.remove(&name);
                        continue;
                    }
                }
            }
            if let Some((_, Some(record))) = self.0.get(&name) {
                merge_record(runs, record.clone());
            }
        }
        Ok(())
    }
}

fn summary(file: &str, r: &Obj) -> Result<Option<Record>> {
    if !retro::is_run(r) {
        return Ok(None);
    }
    let text = |k| r.try_text(k).map(str::to_owned);
    let optional = |k| text(k).map(|s| (!s.is_empty()).then_some(s));
    Ok(Some(Record {
        file: file.into(),
        ts: text("ts")?,
        // A review filed `cliRun` as given before it filed it resolved (realm @nick/craft, node
        // #984); snapshots name the canonical run directory.
        run: optional("cliRun")?.map(|run| path_name(Path::new(&run))),
        project: text("project")?,
        kind: text("name")?,
        backend: text("runtime")?,
        verdict: optional("verdict")?,
    }))
}

fn merge_record(runs: &mut BTreeMap<String, Run>, record: Record) {
    let key = record
        .run
        .as_deref()
        .map_or_else(|| format!("record:{}", record.file), run_key);
    let timestamp = time::stamp_ms(&record.ts)
        .and_then(|t| u64::try_from(t).ok())
        .unwrap_or(0);
    let run = runs.entry(key.clone()).or_insert_with(|| Run {
        key,
        repo: record.project.clone(),
        kind: record.kind.clone(),
        backend: record.backend.clone(),
        status: "recorded".into(),
        verdict: record.verdict.clone(),
        started_ms: timestamp,
        live: false,
        executions: Vec::new(),
        record: None,
    });
    if run.record.as_ref().is_none_or(|r| r.ts <= record.ts) {
        if run.executions.is_empty() {
            run.verdict.clone_from(&record.verdict);
            run.started_ms = timestamp;
        }
        run.record = Some(record);
    }
}
