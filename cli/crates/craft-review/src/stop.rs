//! Stopping a run on the account's usage limit (realm @nick/craft, nodes #299, #300), as
//! `integrations/shared/usage-limit.mjs` stops the engines: every dispatch after a limit fails the same way until
//! it resets, so a run that keeps handing out tasks spends them on agents that cannot answer.
//!
//! Two stops. The host saw the limit's own text — an agent's error or short answer — and says so on
//! `submit` (`--limit`): the run stops at once, the answers that did come in kept. Or a dispatch
//! round — a lens round, the verification, as the engine's `limitStop.round` opens them — settled
//! with every task in it dead after its retries, no live answer at all. The host says what each dead
//! agent last wrote (`--died`), and the stop names what most of them said (realm @nick/craft, node
//! #666); where none said anything it is most likely the limit or an outage. A transient rate limit
//! is neither: its agent dies alone and is asked for again.
//!
//! A stopped run is not done: its report says INCOMPLETE with why and how to resume, its unanswered
//! tasks are held as they were first handed out, and the next `submit` without `--limit` hands them
//! out again.

use craft_store::js::JsStr;
use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Error;
use crate::finished;
use crate::report;
use crate::state::{Phase, RunState, TaskKind, TaskState};

use craft_step::stop::TEXT_MAX as LIMIT_TEXT_MAX;
pub use craft_step::stop::{Cause, Stop, deaths, limit};

/// How many of the dead agents' lines a stop names, the most said first.
const SAID_SHOWN: usize = 3;

/// The round of the repository's own reviewers running alone, as a stop names it.
const ALONE_ROUND: &str = "the round of the repository's own reviewers";

/// The dispatch round the run is in and whether any task of it answered: a lens round, the
/// verification (all its waves one round, as the engine watches it), or none — the scouts, the dedup and the judges are single
/// steps whose death the run already reports, as the engine leaves them out of its rounds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Watch {
    pub round: Option<String>,
    pub live: bool,
    /// What each of the round's dead agents last wrote, by its task's id, each line with its ids
    /// folded: a task asked again keeps only its last.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub said: BTreeMap<String, String>,
}

/// The dispatch round the run's pending tasks belong to.
fn round_of(run: &RunState) -> Option<String> {
    match run.phase {
        // The repository's own reviewers the allowed list names, running alone before any lens
        // round (realm @nick/craft, node #844): a round of their own, which stops the run when it
        // dies whole, as a lens round does.
        Phase::Lenses if run.rounds.round == 0 => Some(ALONE_ROUND.into()),
        Phase::Lenses => Some(format!("lens round {}", run.rounds.round)),
        Phase::Verify => Some("the verification".into()),
        Phase::Scout
        | Phase::RedTeam
        | Phase::Seam
        | Phase::Dedup
        | Phase::Match
        | Phase::Rules
        | Phase::Critic
        | Phase::CriticLenses
        | Phase::Done => None,
    }
}

/// Opens the watch on the round this submit answers, a new one when the round changed.
pub(crate) fn open(run: &mut RunState) {
    let round = round_of(run);
    if run.watch.round != round {
        run.watch = Watch {
            round,
            ..Watch::default()
        };
    }
}

/// Keeps what this submit's dead agents last wrote (`died`, each `<task id>=<line>`) for the
/// round's stop; an entry with no `=`, no line or an id that is no task of the run is passed over.
pub(crate) fn hear(run: &mut RunState, died: &[String]) {
    for (id, line) in died.iter().filter_map(|d| d.split_once('=')) {
        let line = folded(line);
        if !line.is_empty() && run.tasks.iter().any(|t| t.id == id) {
            run.watch.said.insert(id.to_owned(), line);
        }
    }
}

/// `line` as one line, capped, each id in it — a run of hex digits and dashes holding 8 or more hex
/// digits, as a request id or a UUID is — folded to `…`, so the agents that said one thing count together.
fn folded(line: &str) -> String {
    let one = line.js_split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    let mut id = String::new();
    let flush = |id: &mut String, out: &mut String| {
        if id.chars().filter(char::is_ascii_hexdigit).count() >= 8 {
            out.push('…');
        } else {
            out.push_str(id);
        }
        id.clear();
    };
    for c in one.chars() {
        if c.is_ascii_hexdigit() || c == '-' {
            id.push(c);
        } else {
            flush(&mut id, &mut out);
            out.push(c);
        }
    }
    flush(&mut id, &mut out);
    out.chars().take(LIMIT_TEXT_MAX).collect()
}

/// What the dead agents said, the most said first: `` N said `line` ``, joined.
fn said_of(said: &BTreeMap<String, String>) -> Option<String> {
    let mut counts: BTreeMap<&String, u32> = BTreeMap::new();
    for line in said.values() {
        *counts.entry(line).or_default() += 1;
    }
    let mut lines: Vec<(&String, u32)> = counts.into_iter().collect();
    lines.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let shown: Vec<String> = lines
        .into_iter()
        .take(SAID_SHOWN)
        .map(|(l, n)| format!("{n} said `{}`", l.replace('`', "'")))
        .collect();
    (!shown.is_empty()).then(|| shown.join(", "))
}

/// Whether the round settled with every task in it dead: none pending, none answered alive. A task
/// the host abandoned at its deadline was a live agent that took too long, as the engine reads a
/// deadline fire (`integrations/shared/usage-limit.mjs`, realm @nick/craft, #299): a round with one is not dead, and
/// goes on with its failed tasks.
pub(crate) fn round_died(run: &RunState) -> Option<Stop> {
    let settled = run.tasks.iter().all(|t| t.state != TaskState::Pending);
    let dead = !run.tasks.is_empty() && !run.tasks.iter().any(|t| t.abandoned);
    if !settled || !dead || run.watch.live {
        return None;
    }
    let r = run.watch.round.as_ref()?;
    let text = format!("every agent dispatched in {r} died with no answer");
    Some(match said_of(&run.watch.said) {
        Some(said) => Stop {
            cause: Cause::Deaths,
            text: format!("{text}; of {} agent(s), {said}", run.tasks.len()),
            told: true,
        },
        None => deaths(text),
    })
}

/// A round that died whole, `stop`: the run held for a resume ([`hold`]) — but the repository's own
/// reviewers running alone, which no lens round follows, that die whole again on the resume of
/// their own stop would die on every resume: the run goes on to its end INCOMPLETE instead, naming
/// them and what they last wrote (realm @nick/craft, node #844). Returns whether the run goes on.
pub(crate) fn died(run: &mut RunState, stop: Stop) -> bool {
    if run.watch.round.as_deref() != Some(ALONE_ROUND) || !run.extra.alone_stopped {
        run.extra.alone_stopped |= run.watch.round.as_deref() == Some(ALONE_ROUND);
        hold(run, stop);
        return false;
    }
    let agents: Vec<&str> = run
        .tasks
        .iter()
        .filter_map(|t| {
            if let TaskKind::Extra { agent } = &t.kind {
                Some(agent.as_str())
            } else {
                None
            }
        })
        .collect();
    run.not_run.push(format!(
        "{}, again on the resume of its stop ({}): their review did not happen, and the run ends rather than stopping once more",
        stop.text,
        agents.join(", ")
    ));
    true
}

/// Stops the run: every task not answered is held as first handed out, to be handed out again —
/// but one abandoned at its deadline, which stays failed. Its counted refused file (`counted`) is
/// kept, so one still in place is not read as a new answer on the resume.
pub(crate) fn hold(run: &mut RunState, stop: Stop) {
    craft_step::stop::hold(&mut run.tasks);
    run.watch = Watch::default();
    run.stopped = Some(stop);
}

/// How to resume the run in `dir`, as what drives it resumes it.
pub(crate) fn resume(dir: &Path, run: &RunState) -> String {
    craft_step::stop::resume_of("review", dir, run.driven.as_ref())
}

/// How to resume the run in `dir`, as what its state says drives it; the step protocol's own when
/// its state cannot be read.
#[must_use]
pub fn resume_in(dir: &Path) -> String {
    let driven = crate::state::load(dir).ok().and_then(|s| s.driven);
    craft_step::stop::resume_of("review", dir, driven.as_ref())
}

/// The step of the stopped run in `dir`: done for the host, INCOMPLETE, its report written with
/// what it has, the stop and how to resume it.
///
/// # Errors
/// When the report cannot be written.
pub(crate) fn step(dir: &Path, run: &RunState) -> Result<Value, Error> {
    let Some(stop) = &run.stopped else {
        return Ok(Value::Null);
    };
    let line = format!(
        "{}. Resume {}: `{}`",
        stop.note(),
        stop.when(),
        resume(dir, run)
    );
    let mut shown = run.clone();
    crate::rereview::restore_cleared(&mut shown.chain);
    shown.not_run.push(line.clone());
    crate::verify::stood(&mut shown);
    // The branch's next round builds on this one, not on an older round (realm @nick/craft, node
    // #982). A failure here is noted rather than returned as Err, because `state.json` is already
    // committed and failing now would skip `noted::forget` and telemetry filing.
    let unlinked = crate::rereview::interrupted::file(dir, run)
        .err()
        .map(|e| format!("{}: {e}", crate::rereview::interrupted::NOT_LEFT));
    if let Some(why) = &unlinked {
        shown.notes.push(format!(
            "{why}: the branch's next round builds on an older round"
        ));
    }
    let verdict = report::verdict(&shown);
    report::write(dir, &shown, &verdict)?;
    let mut done = finished::step(dir, &shown, &verdict);
    if let Some(obj) = done.as_object_mut() {
        obj.insert("line".into(), json!(format!("{verdict} — {line}")));
        obj.insert("stopped".into(), json!(stop));
        obj.insert("resume".into(), json!(resume(dir, run)));
        if let Some(why) = unlinked {
            obj.insert("unlinked".into(), json!(why));
        }
    }
    Ok(done)
}
