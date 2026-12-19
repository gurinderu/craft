//! Synchronous snapshot publication before the lossy stderr stream (#821 in @nick/craft).
mod apply;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use craft_store::monitor::{Snapshot, now_ms, path_name, publish};

use super::HostKind;
use super::events::Event;

#[derive(Debug)]
pub(super) struct Recorder {
    store: PathBuf,
    snapshot: Snapshot,
    round: usize,
    warned: Option<String>,
    json: bool,
}

impl Recorder {
    pub(super) fn new(
        kind: &str,
        backend: HostKind,
        repo: &Path,
        run: Option<&Path>,
        json: bool,
    ) -> Result<Self, craft_store::StoreError> {
        let store = craft_store::read::home_store().ok_or_else(|| {
            craft_store::StoreError::Refused("no home directory for the run store".into())
        })?;
        let backend = match backend {
            HostKind::Codex => "codex",
            HostKind::Agy => "agy",
            HostKind::Pi => "pi",
            HostKind::OpenCode => "opencode",
        };
        let snapshot = Snapshot::new(path_name(repo), kind.into(), backend.into())?;
        let mut recorder = Self {
            store,
            snapshot,
            round: 0,
            warned: None,
            json,
        };
        recorder.snapshot.run = run.map(path_name);
        recorder.save();
        Ok(recorder)
    }

    pub(super) fn observe(&mut self, event: &Event) {
        if self.apply(event) {
            self.snapshot.updated_ms = now_ms();
            self.save();
        }
    }

    fn save(&mut self) {
        match publish(&self.store, &self.snapshot) {
            Ok(()) => self.warned = None,
            Err(e) => {
                let why = e.to_string();
                if self.warned.as_ref() != Some(&why) {
                    warn(self.json, &why);
                    self.warned = Some(why);
                }
            }
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if self.snapshot.finished_ms.is_none() {
            self.snapshot.finish(false);
            self.save();
        }
    }
}

/// A publication refusal must not enter the queue whose losses it is independent of.
pub(super) fn warn(json: bool, why: &str) {
    use std::io::Write;
    let line = format!(
        "⚠️ live run snapshot could not be saved: {}",
        craft_review::plain::escaped_line(why)
    );
    let text = if json {
        crate::printed::json(&Event::Log { line }).unwrap_or_default()
    } else {
        line
    };
    let _unheard = writeln!(std::io::stderr().lock(), "{text}");
}
