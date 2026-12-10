//! What spent a gate's one time budget (realm @nick/craft, node #898): each run that started, as it
//! is shown, and how long it ran — what a tool the budget never let start is told, the longest
//! first, so its note names the runs that took the time rather than a run cut after none.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// At most this many of the runs that spent the budget are named; the rest are counted.
const SPENT_NAMED: usize = 3;

/// At most this many characters of a run's command are shown where it is named.
pub(super) const SHOWN_MAX: usize = 120;

/// Each run that started, as it is shown, and how long it ran.
#[derive(Debug, Default)]
pub(super) struct Spent(Mutex<Vec<(String, Duration)>>);

impl Spent {
    /// Keeps that `program args` ran for `took`.
    pub(super) fn ran(&self, program: &str, args: &[&str], took: Duration) {
        if let Ok(mut spent) = self.0.lock() {
            spent.push((shown(program, args), took));
        }
    }

    /// Why a run could not start: the `budget`, and the longest runs that spent it.
    pub(super) fn said(&self, budget: Duration) -> String {
        let mut spent = self.0.lock().map(|s| s.clone()).unwrap_or_default();
        spent.sort_by_key(|(_, d)| std::cmp::Reverse(*d));
        let named: Vec<String> = spent
            .iter()
            .take(SPENT_NAMED)
            .map(|(cmd, d)| format!("`{cmd}` ({}s)", d.as_secs()))
            .collect();
        let more = spent.len().saturating_sub(SPENT_NAMED);
        let by = match (named.is_empty(), more) {
            (true, _) => "spent before it, with no run ended".to_owned(),
            (false, 0) => format!("spent by {}", named.join(", ")),
            (false, _) => format!("spent by {} and {more} more", named.join(", ")),
        };
        format!("the gate's {}s time budget was {by}", budget.as_secs())
    }
}

/// How a run is named where it spent the budget: the command a dev shell ran (what follows `nix
/// develop … -c`), else the program's file name and its arguments, cargo's JSON switch left out.
pub(super) fn shown(program: &str, args: &[&str]) -> String {
    let name = Path::new(program)
        .file_name()
        .map_or(program.into(), |n| n.to_string_lossy());
    let inside = (name == "nix")
        .then(|| args.iter().position(|a| *a == "-c"))
        .flatten()
        .and_then(|at| args.get(at + 1..));
    let mut words: Vec<&str> = match inside {
        Some(ran) => ran.to_vec(),
        None => std::iter::once(name.as_ref())
            .chain(args.iter().copied())
            .collect(),
    };
    words.retain(|a| *a != "--message-format=json");
    let all = words.join(" ");
    if all.chars().count() <= SHOWN_MAX {
        return all;
    }
    let cut: String = all.chars().take(SHOWN_MAX).collect();
    format!("{cut}…")
}
