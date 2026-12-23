//! Which open findings of the prior round the fix commits could have touched (realm @nick/craft,
//! node #1067): a round that reads fix commits gives an adjudicator at once to every finding whose
//! file changed, and asks one cheap agent, beside the scouts, about the others. Only a finding it
//! names plainly untouched goes without its adjudicator and is carried open as it stands; the rest
//! are judged in a second wave, before the red team and the lenses.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use super::{Chain, Fate, PriorFinding, covered, judge};
use crate::absorbed;
use crate::agent::Model;
use crate::anchor;
use crate::content::{self, ContentError};
use crate::git::{self, Diff};
use crate::memory::SKIPPED;
use crate::profile::Profile;
use crate::prompts::{self, PromptContext, ReScope};
use crate::state::{Task, TaskKind, TaskState};

/// The fewest findings worth asking about: for one the question costs what its adjudicator would.
const ASKED_MIN: usize = 2;
/// The most findings one question names; the rest are judged.
const ASKED_MAX: usize = 30;
/// The longest title a question shows whole; a finding with a longer one is judged.
const TITLE_MAX: usize = 400;
/// The change a question shows whole, within what an agent reads of its prompt file at once, its
/// longest line included: over a longer one nothing can be ruled untouched, so nothing is asked.
const DELTA_MAX: usize = 40_000;
const DELTA_LINES_MAX: usize = 1_200;
const DELTA_LINE_MAX: usize = 900;

/// The first tasks of the prior round's findings, as [`judge::tasks`] gives them, with the
/// adjudicators of the findings asked about replaced by the one task that asks.
///
/// # Errors
/// When a prompt cannot be rendered or a schema read.
pub fn first_tasks(
    ctx: &PromptContext,
    chain: &Chain,
    diff: &Diff,
    profiles: &[Profile],
) -> Result<Vec<Task>, ContentError> {
    let mut out = judge::tasks(ctx, chain, profiles)?;
    let Some((asked, delta)) = ask(ctx, chain, diff) else {
        return Ok(out);
    };
    out.retain(|t| !matches!(t.kind, TaskKind::Adjudicate { prior } if asked.contains(&prior)));
    let findings: Vec<Value> = asked
        .iter()
        .filter_map(|&i| Some(shown(i, chain.priors.get(i)?)))
        .collect();
    out.push(Task::new(
        "touched".into(),
        format!("touched:{}", asked.len()),
        prompts::touched_prompt(ctx, &findings, &delta)?,
        Model::Haiku,
        content::schema("touched")?,
        TaskKind::Touched { priors: asked },
    ));
    Ok(out)
}

/// The adjudicators of the findings asked about that `tasks` neither names untouched nor holds an
/// adjudicator of: none before the question is settled, and none once they are handed out.
///
/// # Errors
/// As [`first_tasks`].
pub fn second_tasks(
    ctx: &PromptContext,
    chain: &Chain,
    tasks: &[Task],
    profiles: &[Profile],
) -> Result<Vec<Task>, ContentError> {
    let Some((asked, ask)) = question(tasks) else {
        return Ok(Vec::new());
    };
    let quiet = untouched(ask);
    let judged = judged_in(tasks);
    let wanted = |i: &usize| asked.contains(i) && !quiet.contains(i) && !judged.contains(i);
    let mut out = judge::tasks(ctx, chain, profiles)?;
    out.retain(|t| matches!(&t.kind, TaskKind::Adjudicate { prior } if wanted(prior)));
    Ok(out)
}

/// Carries each finding asked about that got no adjudicator among `tasks` still open, its row as it
/// is; its file did not change, so its line is where it was found. Returns the note of a question
/// that got no valid answer.
pub(super) fn carry(chain: &mut Chain, tasks: &[Task]) -> Option<String> {
    let (asked, ask) = question(tasks)?;
    let judged = judged_in(tasks);
    for &i in asked.iter().filter(|i| !judged.contains(i)) {
        if let Some(p) = chain.priors.get_mut(i).filter(|p| p.fate == Fate::Pending) {
            p.fate = Fate::StillOpen;
            p.located = true;
            chain.untouched.push(i);
        }
    }
    (ask.state != TaskState::Answered).then(|| {
        format!(
            "the agent that says which open findings the fixes could have touched gave no valid answer ({}): each of the {} was judged again",
            ask.error.as_deref().unwrap_or("no answer"),
            asked.len()
        )
    })
}

/// The task that asks, and the places in the chain's priors of the findings it asks about.
fn question(tasks: &[Task]) -> Option<(&[usize], &Task)> {
    tasks.iter().find_map(|t| {
        let TaskKind::Touched { priors } = &t.kind else {
            return None;
        };
        Some((priors.as_slice(), t))
    })
}

/// The priors `tasks` holds an adjudicator of.
fn judged_in(tasks: &[Task]) -> BTreeSet<usize> {
    tasks
        .iter()
        .filter_map(|t| {
            let TaskKind::Adjudicate { prior } = t.kind else {
                return None;
            };
            Some(prior)
        })
        .collect()
}

/// The findings the answer of `ask` names untouched, and nothing else of them.
fn untouched(ask: &Task) -> BTreeSet<usize> {
    let answer = ask
        .answer
        .as_ref()
        .filter(|_| ask.state == TaskState::Answered);
    let said = answer
        .and_then(|a| a.get("findings"))
        .and_then(Value::as_array);
    let mut quiet: BTreeMap<u64, bool> = BTreeMap::new();
    for v in said.into_iter().flatten() {
        if let Some(id) = v.get("id").and_then(Value::as_u64) {
            *quiet.entry(id).or_insert(true) &= judge::field(v, "verdict") == "untouched";
        }
    }
    quiet
        .into_iter()
        .filter(|(_, q)| *q)
        .filter_map(|(id, _)| usize::try_from(id).ok())
        .collect()
}

/// The findings to ask about and the change to ask of; `None` when every open finding is judged at
/// once: the round reads the whole diff or what an INCOMPLETE round left, whose findings may be an
/// earlier round's than its start; it does not read from where the prior round read or before; the
/// change cannot be shown whole; or fewer than [`ASKED_MIN`] stand in a file that did not change.
fn ask(ctx: &PromptContext, chain: &Chain, diff: &Diff) -> Option<(Vec<usize>, String)> {
    let prior = chain.prior.as_ref().filter(|p| !p.incomplete)?;
    if ctx.re_review != ReScope::Fixes || chain.period > 0 || chain.unchanged.is_some() {
        return None;
    }
    let cwd = Path::new(&ctx.repo);
    let from = prior.read_from();
    let open: Vec<(usize, &str)> = chain
        .priors
        .iter()
        .enumerate()
        .filter(|(_, p)| askable(p))
        .map(|(i, p)| (i, p.row.file.as_str()))
        .collect();
    if open.len() < ASKED_MIN || !git::holds(cwd, &prior.head, from) {
        return None;
    }
    let mut asked = in_unchanged_files(cwd, from, diff, &open)?;
    asked.truncate(ASKED_MAX);
    let delta = git::relative_diff(cwd, diff.since(), "").ok()?;
    (asked.len() >= ASKED_MIN && whole(&delta)).then_some((asked, delta))
}

/// Whether `delta` can be shown whole: an empty one shows nothing to ask of, and a binary file's
/// change is only named.
fn whole(delta: &str) -> bool {
    !delta.trim().is_empty()
        && delta.len() <= DELTA_MAX
        && delta.lines().count() <= DELTA_LINES_MAX
        && delta
            .lines()
            .all(|l| l.len() <= DELTA_LINE_MAX && !l.starts_with("Binary files "))
}

/// Whether `p` may be asked about: open, checked by a verifier, settled by its last judge if it had
/// one, naming a file, and shown whole. Every other finding keeps its adjudicator.
fn askable(p: &PriorFinding) -> bool {
    let r = &p.row;
    p.fate == Fate::Pending
        && r.disposition == "open"
        && r.tier != SKIPPED
        && !r.file.is_empty()
        && r.title.chars().count() <= TITLE_MAX
        && !absorbed::unsettled(&r.why)
        && absorbed::sites(&r.why).1 == 0
}

/// The places among `open` whose file is a regular one git tracks and watches, unchanged since the
/// commit `from`, the working tree included, and not in `diff`; `None` when git cannot tell. A
/// merged trunk's change of a file counts, though `diff` leaves it out.
fn in_unchanged_files(
    cwd: &Path,
    from: &str,
    diff: &Diff,
    open: &[(usize, &str)],
) -> Option<Vec<usize>> {
    let top = git::toplevel(cwd).ok()?;
    let root = top.to_string_lossy();
    let changed = covered::changed(&top, from, &["."])?;
    let named: Vec<(usize, String)> = open
        .iter()
        .filter_map(|(i, f)| Some((*i, anchor::within(f, &root)?)))
        .collect();
    let mut args = vec!["--literal-pathspecs", "ls-files", "-v", "-s", "-z", "--"];
    args.extend(named.iter().map(|(_, f)| f.as_str()));
    let listed = git::git_bytes(&top, &args).ok()?;
    let listed = String::from_utf8_lossy(&listed);
    let watched: BTreeSet<&str> = listed.split('\0').filter_map(regular).collect();
    Some(
        named
            .iter()
            .filter(|(_, f)| {
                watched.contains(f.as_str()) && !changed.contains(f) && !diff.files.contains(f)
            })
            .map(|(i, _)| *i)
            .collect(),
    )
}

/// The path of a line of `git ls-files -v -s` that names a regular file git watches (`H`), merged:
/// no link, submodule, conflicted stage, `--skip-worktree` or `--assume-unchanged` entry.
fn regular(line: &str) -> Option<&str> {
    let (entry, path) = line.split_once('\t')?;
    let mut words = entry.split(' ');
    let watched = words.next() == Some("H");
    let file = matches!(words.next(), Some("100644" | "100755"));
    (watched && file && words.nth(1) == Some("0")).then_some(path)
}

/// The finding `p`, at `i` among the priors, as the question shows it: its rationale bounded, and
/// the reports folded into it.
fn shown(i: usize, p: &PriorFinding) -> Value {
    let r = &p.row;
    json!({
        "id": i, "file": r.file, "line": r.line, "symbol": r.symbol, "title": r.title,
        "why": prompts::sanitize(&absorbed::without_absorbed(&r.why)),
        "alsoReported": absorbed::sites(&r.why).0,
    })
}

#[cfg(test)]
mod tests;
