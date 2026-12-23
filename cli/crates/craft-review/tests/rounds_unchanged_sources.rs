//! A round whose integration points' sources were asked for and not obtained judged another system
//! without its code: it vouches for its chain to no later run (realm @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::rounds::{at, clean_round, commit, drive, ended_at_once, read_again, repo};
use craft_review::project::{self, IntegrationPoint, ProjectProfile};
use craft_review::sources::{Git, SourcesSetup, spec};
use craft_review::step::{self, StartOptions};
use serde_json::json;

const URL: &str = "https://example.com/kube-ovn/kube-ovn";
const WHY: &str = "without the sources of an integration point";

/// A branch over an integration point whose remote is never there, so its source is what the cache
/// holds.
struct Pointed {
    repo: tempfile::TempDir,
    runs: tempfile::TempDir,
}

impl Pointed {
    fn new() -> Self {
        let b = Self {
            repo: repo(),
            runs: tempfile::tempdir().unwrap(),
        };
        let point = IntegrationPoint::parse(&format!("kube-ovn={URL}@v1.0.0")).unwrap();
        let (path, common) = b.profile();
        let profile = ProjectProfile::new(common, vec![point], Vec::new()).unwrap();
        project::save(&path, &profile).unwrap();
        b
    }

    /// Where the reviewer's profile is, and the repository it is of.
    fn profile(&self) -> (PathBuf, String) {
        let projects = self.runs.path().join("projects");
        project::profile_path(&projects, self.repo.path()).unwrap()
    }

    fn cache(&self) -> PathBuf {
        self.runs.path().join("sources")
    }

    /// Puts the source where a run finds it, or takes it away.
    fn reachable(&self, yes: bool) {
        let parts = spec::repo_parts(URL).unwrap();
        let segments = spec::cache_segments(&parts, URL, "v1.0.0");
        let copy = segments.iter().fold(self.cache(), |d, s| d.join(s));
        if yes {
            std::fs::create_dir_all(copy).unwrap();
        } else {
            std::fs::remove_dir_all(copy).unwrap();
        }
    }

    fn at(&self, name: &str) -> StartOptions {
        let mut git = Git::prompt_free();
        let nowhere = "url.file:///nonexistent/craft-remote.insteadOf";
        git.env.extend([
            ("GIT_CONFIG_COUNT".into(), "1".into()),
            ("GIT_CONFIG_KEY_0".into(), nowhere.into()),
            ("GIT_CONFIG_VALUE_0".into(), URL.into()),
        ]);
        StartOptions {
            sources: Some(SourcesSetup {
                projects: self.runs.path().join("projects"),
                cache: Ok(self.cache()),
                git,
                code_graph: String::new(),
            }),
            ..at(self.repo.path(), self.runs.path(), name)
        }
    }

    /// A clean round `name`, which ends at `verdict`.
    #[track_caller]
    fn round(&self, name: &str, verdict: &str) {
        let done = clean_round(&self.at(name));
        assert_eq!(done["verdict"], json!(verdict), "{done}");
    }

    #[track_caller]
    fn reads(&self, name: &str) {
        let asked = self.at(name);
        let s = read_again(&asked, WHY);
        drive(&asked.run_dir, s, &[]);
    }

    #[track_caller]
    fn keeps(&self, name: &str) {
        ended_at_once(&step::start(&self.at(name)).unwrap());
    }

    fn fix(&self) {
        commit(self.repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    }
}

/// Every repeat reads again while the source is out of reach, and one more once it is there.
#[test]
fn a_round_without_the_sources_it_asked_for_keeps_no_verdict() {
    let b = Pointed::new();
    b.round("r1", "Approve");
    b.reads("r2");
    b.reads("r3");
    b.reachable(true);
    b.reads("r4");
    b.keeps("r5");
    // What the rounds read stands, though the copy they read is gone since.
    b.reachable(false);
    b.keeps("r6");
}

/// The fixes alone were read with the sources, or the branch before them was: either way a part of
/// the branch was judged without.
#[test]
fn a_fix_round_carries_the_sources_its_chain_went_without() {
    for first in [true, false] {
        let b = Pointed::new();
        if first {
            b.reachable(true);
        }
        b.round("r1", "Approve");
        b.fix();
        b.reachable(true);
        if first {
            b.reachable(false);
        }
        b.round("r2", "Warning");
        b.reachable(true);
        b.reads("r3");
        b.keeps("r4");
    }
}

/// A profile that cannot be read names no point, and may hold some.
#[test]
fn a_profile_that_cannot_be_read_keeps_no_verdict() {
    let b = Pointed::new();
    b.reachable(true);
    std::fs::write(Path::new(&b.profile().0), "not = [toml").unwrap();
    b.round("r1", "Approve");
    b.reads("r2");
    b.reads("r3");
}
