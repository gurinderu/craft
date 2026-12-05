//! How many runs of one model a batch keeps in flight against a provider that refuses for its
//! request rate (realm @nick/craft, node #889).
//!
//! Additive increase, multiplicative decrease, one lane per model. A refusal halves the runs of
//! its model in flight (never below one) and holds the model's next start for a while — an
//! exponential backoff, or the provider's own hint when it asks longer, capped — jittered; the
//! refused run is asked again without spending an attempt while its request has free asks left
//! ([`FREE_ASKS_AGAIN`]), and past them fails as any run does. A run of accepted requests widens
//! the lane by one, never above the batch's ceiling. Refusals that keep coming at one at a time
//! past a bound give up, and the caller stops the run.

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};
use std::num::NonZeroUsize;
use std::time::Duration;

use tokio::time::Instant;

/// The first wait of a backoff; each refusal in a row doubles it.
pub const BACKOFF_BASE: Duration = Duration::from_secs(2);
/// The longest wait of a backoff.
pub const BACKOFF_CAP: Duration = Duration::from_secs(60);
/// The longest wait a provider's hint is trusted for: a longer one is a usage limit's, not a
/// rate's, and is cut to this.
pub const HINT_CAP: Duration = Duration::from_secs(120);
/// Refusals in a row at one run at a time after which the pace gives up.
pub const GIVE_UP_REFUSALS: u32 = 8;
/// The waits slept at one run at a time since the last accepted request: the refusal that comes
/// once they reach it gives up.
pub const GIVE_UP_WAIT: Duration = Duration::from_mins(10);
/// How many refusals of one request at its lane's current rate are asked again for free.
///
/// A refusal at the lane's current rate is one that slowed it, or came at one at a time; a refusal
/// of a run started before the lane last slowed is that slowing's own and always free. Past its
/// free asks a request's refusal is a failure like any other — it spends an attempt — and still a
/// refusal to the pace: its lane is held for the backoff before the next start, and at one at a
/// time it counts toward [`GIVE_UP_REFUSALS`]. A request refused this often at its lane's own rate
/// is most likely refused for itself — larger than a tokens-per-minute budget, say — and asking it
/// again for free would hold its model's lane down. Among requests the provider takes it cannot
/// stop the run, since each accepted one ends the refusals in a row; alone at a run's tail it
/// makes three free refusals, one past them and one per later attempt (three attempts in all:
/// six), short of the bound, and fails as a task; two or more refused for everything at the tail
/// reach the bound and stop the run with the rate's resumable cause (realm @nick/craft, node
/// #889).
pub const FREE_ASKS_AGAIN: u32 = 3;
/// How many windows of accepted requests widen a lane to the width it was last refused at.
const PROBE_WINDOWS: usize = 4;

/// A provider's refusal for its request rate, as the batch's caller read it from a run's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// What the provider said, as one line.
    pub said: String,
    /// How long it asked to wait, when it said.
    pub hint: Option<Duration>,
}

/// What the pace made of one refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paced {
    /// A refusal at the lane's current rate: its model starts nothing for `wait`, then keeps `to`
    /// in flight (was `from`; both one when it was one already), and the run's request uses a free
    /// ask to be asked again.
    Slowed {
        from: usize,
        to: usize,
        wait: Duration,
    },
    /// The run started before the lane last slowed, so its refusal is that slowing's: it is asked
    /// again, no free ask used, and nothing else changes.
    Again,
    /// Refused past the bound at one run at a time: nothing more starts.
    GaveUp,
}

/// One model's lane.
#[derive(Debug, Clone)]
struct Lane {
    width: usize,
    /// Moves on each slowing: a refusal of a run started before it is not slowed for again.
    epoch: u64,
    /// Requests accepted since the width last moved.
    streak: usize,
    /// Refusals since the last accepted request: the backoff's exponent.
    refusals: u32,
    /// Of them, those at one run at a time, and what they waited.
    at_one: u32,
    waited_at_one: Duration,
    /// No run of the model starts before this.
    resume_at: Option<Instant>,
    /// How many runs were in flight at the last refusal.
    refused_at: Option<usize>,
}

impl Lane {
    const fn new(width: usize) -> Self {
        Self {
            width,
            epoch: 0,
            streak: 0,
            refusals: 0,
            at_one: 0,
            waited_at_one: Duration::ZERO,
            resume_at: None,
            refused_at: None,
        }
    }
}

/// The pace of a batch: a lane per model, each at most `ceiling` wide.
#[derive(Debug, Clone)]
pub struct Pace {
    ceiling: NonZeroUsize,
    lanes: HashMap<String, Lane>,
    /// How many free asks each request used, by its label: kept across the batches this pace
    /// runs — a request's next attempt in the same invocation has none left — and not in the
    /// run's pace file, so a resume starts each request afresh.
    asked_again: HashMap<String, u32>,
    /// A number from 0 to the one given, both included: how a wait is jittered.
    jitter: fn(u64) -> u64,
    /// The backoff's first wait.
    base: Duration,
    /// The time now, as the batch reads it.
    clock: fn() -> Instant,
}

/// A random number from 0 to `n`, both included.
fn random_to(n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let draw = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    draw % n.saturating_add(1)
}

/// `d` in whole milliseconds, saturated.
fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

impl Pace {
    /// Every lane at `ceiling`.
    #[must_use]
    pub fn new(ceiling: NonZeroUsize) -> Self {
        Self {
            ceiling,
            lanes: HashMap::new(),
            asked_again: HashMap::new(),
            jitter: random_to,
            base: BACKOFF_BASE,
            clock: Instant::now,
        }
    }

    /// The lanes at the widths a run reached before (`saved`, by model), each held to
    /// `ceiling`; a model not among them at `ceiling`.
    #[must_use]
    pub fn resumed(
        ceiling: NonZeroUsize,
        saved: impl IntoIterator<Item = (String, usize)>,
    ) -> Self {
        let mut pace = Self::new(ceiling);
        for (model, width) in saved {
            let width = width.clamp(1, ceiling.get());
            pace.lanes.insert(model, Lane::new(width));
        }
        pace
    }

    /// The pace with its waits jittered by `jitter` (a number from 0 to the one given).
    #[must_use]
    pub fn jittered(mut self, jitter: fn(u64) -> u64) -> Self {
        self.jitter = jitter;
        self
    }

    /// The pace with `base` as its backoff's first wait, in place of [`BACKOFF_BASE`]; the
    /// backoff still stops at [`BACKOFF_CAP`].
    #[must_use]
    pub const fn backing_off(mut self, base: Duration) -> Self {
        self.base = base;
        self
    }

    /// The pace reading the time from `clock`, in place of tokio's: tests alone, with a clock
    /// never behind tokio's, whose sleeps the batch still waits on.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn clocked(mut self, clock: fn() -> Instant) -> Self {
        self.clock = clock;
        self
    }

    /// The time now, by the pace's clock.
    #[must_use]
    pub fn now(&self) -> Instant {
        (self.clock)()
    }

    /// How many runs the batch keeps in flight at most, over every model.
    #[must_use]
    pub const fn ceiling(&self) -> NonZeroUsize {
        self.ceiling
    }

    /// How many runs of `model` may be in flight now.
    #[must_use]
    pub fn width(&self, model: &str) -> usize {
        self.lanes
            .get(model)
            .map_or(self.ceiling.get(), |l| l.width)
    }

    /// Each model's width that a lane holds, by model.
    #[must_use]
    pub fn widths(&self) -> BTreeMap<String, usize> {
        self.lanes
            .iter()
            .map(|(m, l)| (m.clone(), l.width))
            .collect()
    }

    /// The lane's slowings so far, for a run starting now.
    #[must_use]
    pub fn epoch(&self, model: &str) -> u64 {
        self.lanes.get(model).map_or(0, |l| l.epoch)
    }

    /// When `model` may start a run again; `None` when it may now.
    #[must_use]
    pub fn held_until(&self, model: &str, now: Instant) -> Option<Instant> {
        self.lanes
            .get(model)
            .and_then(|l| l.resume_at)
            .filter(|at| *at > now)
    }

    fn lane(&mut self, model: &str) -> &mut Lane {
        let ceiling = self.ceiling.get();
        self.lanes
            .entry(model.to_owned())
            .or_insert_with(|| Lane::new(ceiling))
    }

    /// How long to wait after the `refusals`-th refusal in a row: the backoff, jittered down to
    /// its half; or the hint, capped at [`HINT_CAP`] and jittered up by a quarter, when it is the
    /// longer. A short hint never cuts the backoff, so refusals at one cannot reach the give-up
    /// bound in the time a provider's "try again in 20ms" takes (realm @nick/craft, node #889).
    fn wait(&self, refusals: u32, hint: Option<Duration>) -> Duration {
        let ms = |n| Duration::from_millis(n);
        let doubled = 1u32 << refusals.saturating_sub(1).min(16);
        let full = self.base.saturating_mul(doubled).min(BACKOFF_CAP);
        let half = full / 2;
        let backoff = half + ms((self.jitter)(millis(full.saturating_sub(half))));
        hint.map_or(backoff, |hint| {
            let hint = hint.min(HINT_CAP);
            backoff.max(hint + ms((self.jitter)(millis(hint) / 4)))
        })
    }

    /// A refusal of a run of `model` started at `epoch`, `in_flight` of its runs in flight then,
    /// this one among them.
    pub fn refused(
        &mut self,
        model: &str,
        epoch: u64,
        in_flight: usize,
        refusal: &Refusal,
        now: Instant,
    ) -> Paced {
        if epoch < self.epoch(model) {
            return Paced::Again;
        }
        let refusals = self.lane(model).refusals.saturating_add(1);
        let wait = self.wait(refusals, refusal.hint);
        let lane = self.lane(model);
        let from = lane.width;
        lane.refusals = refusals;
        lane.streak = 0;
        lane.refused_at = Some(in_flight.max(1));
        if from == 1 {
            lane.at_one += 1;
            // Only the waits slept count: the one this refusal would set is never slept on giving up.
            if lane.at_one >= GIVE_UP_REFUSALS || lane.waited_at_one >= GIVE_UP_WAIT {
                return Paced::GaveUp;
            }
            lane.waited_at_one = lane.waited_at_one.saturating_add(wait);
        }
        let to = (from.min(in_flight) / 2).max(1);
        lane.width = to;
        lane.epoch += 1;
        lane.resume_at = Some(now + wait);
        Paced::Slowed { from, to, wait }
    }

    /// Whether the request named `label` has a free ask left ([`FREE_ASKS_AGAIN`]).
    #[must_use]
    pub fn free_ask_left(&self, label: &str) -> bool {
        self.asked_again.get(label).copied().unwrap_or(0) < FREE_ASKS_AGAIN
    }

    /// One free ask of the request named `label` used: by a refusal at its lane's current rate.
    pub fn use_free_ask(&mut self, label: &str) {
        match self.asked_again.get_mut(label) {
            Some(asked) => *asked = asked.saturating_add(1),
            None => {
                self.asked_again.insert(label.to_owned(), 1);
            }
        }
    }

    /// A request of `model` the provider accepted: the refusals in a row end, and after a run of
    /// them the lane widens by one — `(from, to)` then. The run is one window (as many as the
    /// width), [`PROBE_WINDOWS`] of them to step up to the width the provider last refused at.
    pub fn accepted(&mut self, model: &str) -> Option<(usize, usize)> {
        let ceiling = self.ceiling.get();
        // A model never refused has no lane: it is at the ceiling already.
        let lane = self.lanes.get_mut(model)?;
        lane.refusals = 0;
        lane.at_one = 0;
        lane.waited_at_one = Duration::ZERO;
        let from = lane.width;
        if from >= ceiling {
            return None;
        }
        lane.streak += 1;
        let probing = lane.refused_at == Some(from + 1);
        let run = if probing { from * PROBE_WINDOWS } else { from };
        if lane.streak < run {
            return None;
        }
        lane.width = from + 1;
        lane.streak = 0;
        Some((from, from + 1))
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
