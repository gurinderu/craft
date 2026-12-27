//! A triage or an audit the loop stopped — its host could not run the tasks, the round backstop,
//! a missing login — answers one reason with one period, one resume hint, and names its record
//! once, never "no record" beside the stop's INCOMPLETE record (realm @nick/craft, node #758).
use std::marker::PhantomData;

use super::*;
use crate::run::protocol::Lifecycle;

/// [`Fake`]'s tasks; each submit hands them out again when `endless`, so the loop meets its
/// backstop; every stop it files lands.
struct Ends<L> {
    inner: Fake,
    endless: bool,
    filed: RefCell<Vec<Vec<String>>>,
    kind: PhantomData<L>,
}

impl<L: Lifecycle> Protocol for Ends<L> {
    type Life = L;
    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }
    fn submit(&self, _: &Path, _: &Said) -> Stepped<Value> {
        if self.endless {
            return Ok(self
                .inner
                .pending(&self.inner.tasks.iter().collect::<Vec<_>>()));
        }
        Err(anyhow::anyhow!("not asked").into())
    }
    fn recover(&self, _: &Path, _: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        Ok(crate::run::recovered::tests::unknown("not asked"))
    }
    fn comment(&self, _: &Path) -> Result<Value> {
        bail!("not asked")
    }
    fn unfinished(&self, _: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        let lines = not_run.iter().map(|l| (*l).to_owned()).collect();
        self.filed.borrow_mut().push(lines);
        Some(Vec::new())
    }
}

/// The three ends of the loop short of a step that ends the run.
#[derive(Clone, Copy, Debug)]
enum End {
    Host,
    Rounds,
    Login,
}

async fn answer<L: Lifecycle>(end: End) -> (Answer, usize) {
    let (kind, prompt) = match end {
        End::Host => (HostKind::OpenCode, "do a"),
        End::Rounds => (HostKind::Codex, "QUICK"),
        End::Login => (HostKind::Codex, "NOLOGIN"),
    };
    let mut b = Bench::new(kind);
    b.agents = Some(vec!["review-task".into()]);
    let mut inner = b.fake(vec![Spec("a", prompt, None)]);
    if matches!(end, End::Host) {
        let worktree = b.path("worktree");
        std::fs::create_dir_all(&worktree).unwrap();
        inner.worktree = Some(worktree);
    }
    let f = Ends::<L> {
        inner,
        endless: matches!(end, End::Rounds),
        filed: RefCell::default(),
        kind: PhantomData,
    };
    let a = b.drive(&f).await;
    let filed = f.filed.borrow().len();
    (a, filed)
}

fn says_one_reason_hint_and_record(end: End, a: &Answer, filed: usize, none: &str) {
    let text = &a.text;
    assert!(!a.finished, "{end:?}: {text}");
    let why = match end {
        End::Host => "cannot run its tasks",
        End::Rounds => "gave up after 51 rounds",
        End::Login => "is not logged in",
    };
    assert!(text.contains(why), "{end:?}: {text}");
    assert_eq!(filed, 1, "{end:?}: the stop is filed once: {text}");
    assert_eq!(
        text.matches("To resume it: ").count(),
        1,
        "{end:?}: one hint: {text}"
    );
    assert!(!text.contains(".."), "{end:?}: one period: {text}");
    assert_eq!(
        text.matches(crate::run::refiled::IN_STORE).count(),
        1,
        "{end:?}: the record named once: {text}"
    );
    assert!(!text.contains(none), "{end:?}: no record denied: {text}");
}

#[tokio::test]
async fn a_stopped_triage_says_one_reason_one_hint_and_its_record_once() {
    for end in [End::Host, End::Rounds, End::Login] {
        let (a, filed) = answer::<crate::run::triage::Triage>(end).await;
        assert!(a.text.starts_with("Triage incomplete: "), "{}", a.text);
        says_one_reason_hint_and_record(end, &a, filed, "No terminal triage record");
    }
}

#[tokio::test]
async fn a_stopped_audit_says_one_reason_one_hint_and_its_record_once() {
    for end in [End::Host, End::Rounds, End::Login] {
        let (a, filed) = answer::<crate::run::audit::Audit>(end).await;
        assert!(a.text.starts_with("Audit incomplete: "), "{}", a.text);
        says_one_reason_hint_and_record(end, &a, filed, "No finished pass was established");
    }
}
