//! A refused run's spend: a run the batch asks again for its request rate, or gives up on, is a
//! process its host ran, and what the host said it spent is said with its refusal (realm
//! @nick/craft, node #892).

use std::path::PathBuf;
use std::sync::Mutex;

use super::*;
use crate::{Spent, Usage};

const SPENT: Spent = Spent {
    usage: Some(Usage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
    }),
    cost_usd: Some(0.5),
};

/// Says no answer and a refusal, with [`SPENT`], as often as `refusals` says; then answers.
struct Provider {
    refusals: Mutex<usize>,
}

impl AgentBackend for Provider {
    async fn run(&self, _request: &AgentRequest) -> Result<AgentReply, AgentError> {
        tokio::time::sleep(Duration::from_millis(10)).await;
        let mut left = self.refusals.lock().unwrap();
        if *left == 0 {
            return Ok(AgentReply {
                structured: None,
                text: Some("ok".into()),
                usage: None,
                cost_usd: None,
                denials: Vec::new(),
                identity: None,
            });
        }
        *left -= 1;
        Err(AgentError::NoAnswer {
            stderr: "429 Too Many Requests".into(),
            stdout: String::new(),
            spent: SPENT,
        })
    }
}

fn refused(o: &Result<AgentReply, AgentError>) -> Option<Refusal> {
    let Err(AgentError::NoAnswer { stderr, .. }) = o else {
        return None;
    };
    stderr.contains("429").then(|| Refusal {
        said: stderr.clone(),
        hint: Some(Duration::ZERO),
    })
}

fn request() -> AgentRequest {
    AgentRequest {
        label: "r".into(),
        agent: None,
        prompt: String::new(),
        model: None,
        thinking: None,
        schema: None,
        allowed_tools: Vec::new(),
        cwd: PathBuf::from("."),
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
    }
}

async fn ran(refusals: usize, (n, ceiling): (usize, usize)) -> (Batch, Vec<RunEvent>) {
    let provider = Arc::new(Provider {
        refusals: Mutex::new(refusals),
    });
    let mut pace = Pace::new(NonZeroUsize::new(ceiling).unwrap()).jittered(|_| 0);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let batch = run_paced(
        provider,
        vec![request(); n],
        &mut pace,
        &refused,
        tx,
        std::future::pending(),
    )
    .await;
    let mut events = Vec::new();
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    (batch, events)
}

fn refusals(events: &[RunEvent]) -> Vec<(usize, Spent, bool)> {
    events
        .iter()
        .filter_map(|e| match e {
            RunEvent::Refused {
                index,
                spent,
                again,
            } => Some((*index, *spent, *again)),
            RunEvent::Started { .. }
            | RunEvent::Finished { .. }
            | RunEvent::Failed { .. }
            | RunEvent::Paced { .. } => None,
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_run_asked_again_for_its_rate_says_what_it_spent() {
    let (batch, events) = ran(1, (1, 2)).await;
    let Batch::Complete(out) = batch else {
        panic!("stopped");
    };
    assert!(out[0].is_ok(), "{out:?}");
    assert_eq!(refusals(&events), [(0, SPENT, true)]);
}

#[tokio::test(start_paused = true)]
async fn a_run_kept_past_its_free_asks_says_no_refusal_its_outcome_carries_its_spend() {
    let free = usize::try_from(FREE_ASKS_AGAIN).unwrap();
    let (batch, events) = ran(free + 1, (1, 2)).await;
    let Batch::Complete(out) = batch else {
        panic!("stopped");
    };
    assert!(
        matches!(&out[0], Err(AgentError::NoAnswer { spent, .. }) if *spent == SPENT),
        "{out:?}"
    );
    assert_eq!(
        refusals(&events),
        vec![(0, SPENT, true); free],
        "each free ask said once; the kept one not"
    );
}

#[tokio::test(start_paused = true)]
async fn the_run_the_pace_gave_up_on_says_what_it_spent_though_its_outcome_is_the_give_up() {
    let (batch, events) = ran(usize::MAX, (6, 4)).await;
    let Batch::Complete(out) = batch else {
        panic!("stopped");
    };
    let gave_up: Vec<usize> = out
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, Err(AgentError::RateRefused(_))))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(gave_up.len(), 1, "{out:?}");
    let last = refusals(&events)
        .into_iter()
        .filter(|r| !r.2)
        .collect::<Vec<_>>();
    assert_eq!(last, [(gave_up[0], SPENT, false)]);
}
