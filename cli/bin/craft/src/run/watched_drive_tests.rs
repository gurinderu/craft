//! Every submit the loop makes is watched for what it waits on — a resume's first submit too, which
//! may be the one that joins the change's mutants (realm @nick/craft, node #948).

use std::cell::Cell;
use std::path::Path;

use anyhow::Result;
use craft_review::cancel::Cancel;
use craft_step::claude::lock::Held;
use serde_json::Value;

use super::super::HostKind;
use super::super::protocol::{Protocol, Said, Seen, Stepped};
use super::super::waits::Watch;
use super::{Bench, Fake, Spec};

/// The fake binary, counting the submits handed in watched.
struct Watched {
    inner: Fake,
    watched: Cell<usize>,
}

impl Protocol for Watched {
    type Life = super::super::protocol::Review;

    fn start(&self, cancel: &Cancel) -> Result<Value> {
        self.inner.start(cancel)
    }

    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        self.inner.submit(run, said)
    }

    fn submit_watched(&self, run: &Path, said: &Said, _watch: &Watch<'_>) -> Stepped<Value> {
        self.watched.set(self.watched.get() + 1);
        self.inner.submit(run, said)
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        self.inner.recover(run, seen, held)
    }

    fn comment(&self, run: &Path) -> Result<Value> {
        self.inner.comment(run)
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.unfinished(run, not_run)
    }
}

#[tokio::test]
async fn a_resume_s_submit_and_every_round_s_are_watched() {
    let bench = Bench::new(HostKind::Codex);
    let f = Watched {
        inner: bench.fake(vec![Spec("a", "do a", None)]),
        watched: Cell::new(0),
    };
    // The run laid out as its start left it, then resumed.
    f.inner.start(&Cancel::default()).unwrap();
    let answer = bench.drive_from(&f, Some(&bench.path("run"))).await;
    let submits = f.inner.submits.borrow();
    assert!(submits.first().is_some_and(|s| s.resume), "{}", answer.text);
    assert_eq!(f.watched.get(), submits.len(), "{}", answer.text);
}
