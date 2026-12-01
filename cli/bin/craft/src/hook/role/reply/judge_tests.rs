use std::collections::HashMap;
use std::path::Path;

use super::{Decision, Pr, World, judge};
use crate::hook::role::reply::command::Target;

pub const HEAD: &str = "hhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhh";
pub const OLD: &str = "oooooooooooooooooooooooooooooooooooooooo";
pub const NEWER: &str = "nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn";

/// GitHub, git and the store as a table: `pr` the answer, `since` the counts git gives (a commit
/// absent is not in the checkout), `store` the heads a finished run read, or why it is unreadable.
pub struct Fake {
    pub pr: Result<Option<Pr>, String>,
    /// The base each `since` was asked with.
    pub bases: std::cell::RefCell<Vec<Option<String>>>,
    pub since: HashMap<&'static str, u64>,
    pub git: Option<String>,
    pub store: Result<Vec<String>, String>,
}

impl Fake {
    pub fn reviewed_on(reviewed: &[&str]) -> Self {
        Self {
            pr: Ok(Some(Pr {
                url: "https://github.com/o/r/pull/7".into(),
                head: HEAD.into(),
                base: Some("main".into()),
                reviewed: reviewed.iter().map(|s| (*s).to_owned()).collect(),
            })),
            bases: std::cell::RefCell::default(),
            since: HashMap::from([(OLD, 3), (NEWER, 1)]),
            git: None,
            store: Ok(Vec::new()),
        }
    }

    pub fn read(mut self, head: &str) -> Self {
        self.store = Ok(vec![head.to_owned()]);
        self
    }
}

impl World for Fake {
    fn pr(&self, _: &Path, _: &Target) -> Result<Option<Pr>, String> {
        self.pr.clone()
    }

    fn since(
        &self,
        _: &Path,
        from: &str,
        _: &str,
        base: Option<&str>,
    ) -> Result<Option<u64>, String> {
        self.bases.borrow_mut().push(base.map(str::to_owned));
        match &self.git {
            Some(why) => Err(why.clone()),
            None => Ok(self.since.get(from).copied()),
        }
    }

    fn read_head(&self, head: &str) -> Result<bool, String> {
        self.store
            .clone()
            .map(|heads| heads.iter().any(|h| h == head))
    }
}

fn decide(world: &Fake) -> Decision {
    judge(world, Path::new("/r"), &Target::default())
}

#[test]
fn no_fixes_after_the_newest_review_pass() {
    assert_eq!(decide(&Fake::reviewed_on(&[OLD, HEAD])), Decision::NoFixes);
    let mut at_head = Fake::reviewed_on(&[OLD]);
    at_head.since.insert(OLD, 0);
    assert_eq!(decide(&at_head), Decision::NoFixes);
}

#[test]
fn fixes_after_the_newest_review_with_no_run_on_the_head_are_refused_naming_that_review() {
    let refused = Decision::Refused {
        url: "https://github.com/o/r/pull/7".into(),
        head: HEAD.into(),
        reviewed: NEWER.into(),
    };
    assert_eq!(decide(&Fake::reviewed_on(&[OLD, NEWER])), refused);
    assert_eq!(decide(&Fake::reviewed_on(&[NEWER, OLD])), refused);
    let gone = Fake::reviewed_on(&[NEWER, "gone"]);
    assert_eq!(
        decide(&gone),
        refused,
        "a commit gone from the checkout is passed over"
    );
    assert_eq!(
        decide(&Fake::reviewed_on(&[OLD]).read(OLD)).name(),
        "refused"
    );
}

#[test]
fn fixes_are_counted_without_the_base_branch_gh_named() {
    let world = Fake::reviewed_on(&[OLD, NEWER]);
    decide(&world);
    assert_eq!(
        *world.bases.borrow(),
        [Some("main".to_owned()), Some("main".to_owned())]
    );
}

#[test]
fn a_run_that_read_the_head_passes_the_fixes() {
    let world = Fake::reviewed_on(&[OLD]).read(HEAD);
    assert_eq!(decide(&world), Decision::Reviewed);
}

#[test]
fn no_review_or_no_pr_passes() {
    assert_eq!(decide(&Fake::reviewed_on(&[])), Decision::NoReview);
    let mut none = Fake::reviewed_on(&[OLD]);
    none.pr = Ok(None);
    assert_eq!(decide(&none), Decision::NotAPr);
}

#[test]
fn what_stops_the_check_is_said_never_refused() {
    let mut gh = Fake::reviewed_on(&[OLD]);
    gh.pr = Err("gh is not found on PATH".into());
    assert_eq!(
        decide(&gh),
        Decision::NotChecked("gh is not found on PATH".into())
    );
    let mut git = Fake::reviewed_on(&[OLD]);
    git.git = Some("the PR's head hhhh is not in the checkout /r".into());
    assert!(matches!(decide(&git), Decision::NotChecked(w) if w.contains("not in the checkout")));
    let unknown = Fake::reviewed_on(&["gone", "lost"]);
    assert!(matches!(decide(&unknown), Decision::NotChecked(w) if w.contains("none of the 2")));
    let mut store = Fake::reviewed_on(&[OLD]);
    store.store = Err("index.jsonl: Is a directory".into());
    assert!(matches!(decide(&store), Decision::NotChecked(w) if w.contains("run store")));
}

#[test]
fn every_decision_has_its_log_word() {
    let words = [
        Decision::NotAPr,
        Decision::NoReview,
        Decision::NoFixes,
        Decision::Reviewed,
        Decision::NotChecked(String::new()),
    ]
    .map(|d| d.name());
    assert_eq!(
        words,
        [
            "not-a-pr",
            "no-review",
            "passed-no-fixes",
            "passed-reviewed",
            "not-checked"
        ]
    );
}
