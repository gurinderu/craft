//! A branch whose round 1 approved its commit, for the tests of what ends that verdict since (realm
//! @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::restart::{package, red};
use super::rounds::{at, clean_round, drive, ended_at_once, found, read_again};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// The branch, its runs, and the directory of a red gate's tools.
pub struct Approved {
    pub repo: tempfile::TempDir,
    pub runs: tempfile::TempDir,
    pub gate: tempfile::TempDir,
    pub head: String,
    /// The part of the branch its rounds read, the whole when none.
    pub path: Option<String>,
}

impl Approved {
    pub fn new() -> Self {
        Self::by(|_| {})
    }

    /// Approved by a round 1 asked what `ask` adds to a plain one.
    pub fn by(ask: impl Fn(&mut StartOptions)) -> Self {
        let (repo, runs, gate) = (package(), tempfile::tempdir().unwrap(), red());
        let mut asked = at(repo.path(), runs.path(), "r1");
        ask(&mut asked);
        let done = clean_round(&asked);
        assert_eq!(done["verdict"], json!("Approve"), "{done}");
        let head = done["head"].as_str().unwrap().to_owned();
        Self {
            repo,
            runs,
            gate,
            head,
            path: asked.path,
        }
    }

    pub fn at(&self, name: &str) -> StartOptions {
        StartOptions {
            path: self.path.clone(),
            ..at(self.repo.path(), self.runs.path(), name)
        }
    }

    /// The run directory `name`.
    pub fn run(&self, name: &str) -> PathBuf {
        self.runs.path().join(name)
    }

    /// The repeat `name` starts no agent and keeps `verdict`, given as a Warning when it is an
    /// Approve.
    #[track_caller]
    pub fn keeps(&self, name: &str, verdict: &str) {
        let done = step::start(&self.at(name)).unwrap();
        ended_at_once(&done);
        let kept = &done["reReview"]["unchanged"]["verdict"];
        assert_eq!(kept, &json!(verdict), "{done}");
        let given = if verdict == "Approve" {
            "Warning"
        } else {
            verdict
        };
        assert_eq!(done["verdict"], json!(given), "{done}");
    }

    /// The run `asked` reads the whole diff again because of `why`, and once it has finished with
    /// a High of its own, the next repeat keeps that verdict: the cost is paid once.
    #[track_caller]
    pub fn reads_once(&self, asked: &StartOptions, why: &str) {
        let s = read_again(asked, why);
        let high = [found("High", "RS-V", "V: f truncates")];
        let done = drive(&asked.run_dir, s, &high);
        assert_eq!(done["verdict"], json!("Block"), "{done}");
        for repeat in ["after", "after2", "after3"] {
            self.keeps(repeat, "Block");
        }
    }
}

/// Dates the file or directory `path` `secs` seconds from now.
pub fn dated(path: &Path, secs: i64) {
    let by = Duration::from_secs(secs.unsigned_abs());
    let now = SystemTime::now();
    let time = if secs < 0 { now - by } else { now + by };
    let file = std::fs::File::open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// The JSON file `path`, changed by `edit`.
pub fn edited(path: &Path, edit: impl FnOnce(&mut Value)) {
    let mut s: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    edit(&mut s);
    std::fs::write(path, s.to_string()).unwrap();
}
