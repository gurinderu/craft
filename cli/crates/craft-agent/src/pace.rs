//! How many runs of one model a batch keeps in flight against a provider that refuses for its
//! request rate (realm @nick/craft, node #889).
//!
//! Additive increase, multiplicative decrease, one lane per model: a run of accepted requests
//! widens the lane by one, never above the batch's ceiling. One rule for every refusal:
//!
//! - Every refusal holds its model's lane before its next start — for an exponential backoff, or
//!   the provider's own hint when it asks longer, capped — jittered, so nothing goes out in a burst;
//!   a hold already set that ends later is kept.
//! - In one batch each request has [`FREE_ASKS_AGAIN`] free asks. A refusal within them at the
//!   lane's current rate also halves the lane, never below one, and uses a free ask
//!   ([`Paced::Slowed`]); one of a run started before the lane last slowed is that slowing's own
//!   and uses none ([`Paced::Again`]); either way the request is asked again at no attempt. Past its
//!   free asks the refusal only holds the lane: it is the task's failure and spends an attempt.
//! - Only [`Paced::Slowed`] refusals at one run at a time count toward giving up:
//!   [`GIVE_UP_REFUSALS`] of them in a row, or the time the lane was held for them — the hold in
//!   force at each, each stretch counted once — reaching [`GIVE_UP_WAIT`], give up, and
//!   the caller stops the run with the rate's resumable cause. The counts are each model's lane's,
//!   the batch's own, and any accepted request of the model ends them.
//!
//! So a request refused for itself, alone or among requests the provider takes, fails as a task in
//! every round and never stops the run. Three or more requests of one model refused for everything
//! in one batch stop it; requests of different models are counted apart, so fewer per model fail
//! as tasks. Two of one model refused for everything stop it only if the time held for their
//! counted refusals, each stretch once, reaches ten minutes — long provider hints — and else fail
//! as tasks.

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};
use std::num::NonZeroUsize;
use std::time::Duration;

use tokio::time::Instant;

/// The first wait of a backoff; each refusal in a row doubles it.
pub const BACKOFF_BASE: Duration = Duration::from_secs(2);
/// The longest wait of a backoff.
pub const BACKOFF_CAP: Duration = Duration::from_secs(60);
/// How many first waits the longest wait of a backoff is: [`BACKOFF_CAP`] over [`BACKOFF_BASE`],
/// so a backoff begun from another first wait ([`Pace::backing_off`]) stops as far up.
const CAP_IN_BASES: u32 = 30;
/// The longest wait a provider's hint is trusted for: a longer one is a usage limit's, not a
/// rate's, and is cut to this.
pub const HINT_CAP: Duration = Duration::from_secs(120);
/// Refusals in a row at one run at a time after which the pace gives up.
pub const GIVE_UP_REFUSALS: u32 = 8;
/// The time a lane was held for its counted refusals at one run at a time — each stretch once,
/// counted per batch and reset by an accepted request: the counted refusal that comes once it
/// reaches this gives up.
pub const GIVE_UP_WAIT: Duration = Duration::from_mins(10);
/// How many refusals of one request in one batch are asked again at no attempt (the rule: this
/// module's doc).
///
/// A request refused this often at its lane's own rate is most likely refused for itself — larger
/// than a tokens-per-minute budget, say: asking it again for free would hold its model's lane down
/// and, counted toward giving up, stop the run on it. Three refusals within free asks per request
/// are also what makes three requests refused for everything reach [`GIVE_UP_REFUSALS`] in a batch
/// (realm @nick/craft, node #889).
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
    /// A refusal within free asks at the lane's current rate (one that came after the lane last
    /// slowed): its model starts nothing for `wait` — the hold in force, this refusal's backoff or a
    /// longer one set before — then keeps `to` in flight (was `from`; both one when it was one
    /// already); the request uses a free ask to be asked again, and at one at a time the refusal
    /// counts toward giving up, with the time held past what was counted already.
    Slowed {
        from: usize,
        to: usize,
        wait: Duration,
    },
    /// The run started before the lane last slowed, so its refusal is that slowing's: the lane is
    /// held for its current backoff level — jittered as every backoff is, so from half of it up —
    /// or the provider's hint when that is longer, a later hold in force kept; the run is asked
    /// again, no free ask used, nothing counted.
    Again,
    /// Refusals within free asks past the bound at one run at a time: nothing more starts, and the
    /// caller stops the run.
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
    /// Of them, those counted toward giving up, and the time the lane was held for them.
    at_one: u32,
    waited_at_one: Duration,
    /// Where the hold time counted in `waited_at_one` ends: a later counted refusal adds only what
    /// lies past it, so no stretch of a hold is counted twice.
    counted_until: Option<Instant>,
    /// No run of the model starts before this.
    resume_at: Option<Instant>,
    /// How many runs were in flight at the last refusal.
    refused_at: Option<usize>,
}

impl Lane {
    /// No run starts before `until`, nor before a hold already set: the longer is kept, so no
    /// refusal shortens a wait another asked for.
    fn hold(&mut self, until: Instant) -> Instant {
        let at = self.held_to(until);
        self.resume_at = Some(at);
        at
    }

    /// Where the hold would end with one to `until` set: the later of it and the hold in force.
    fn held_to(&self, until: Instant) -> Instant {
        self.resume_at.map_or(until, |at| at.max(until))
    }

    /// The time the lane is held to `until` counted toward giving up, as of `now`: what of it lies
    /// past the time counted already.
    fn count_held(&mut self, now: Instant, until: Instant) {
        let from = self.counted_until.map_or(now, |at| at.max(now));
        self.waited_at_one = self
            .waited_at_one
            .saturating_add(until.saturating_duration_since(from));
        self.counted_until = Some(until.max(from));
    }

    /// The counts toward giving up started again.
    const fn uncount(&mut self) {
        self.at_one = 0;
        self.waited_at_one = Duration::ZERO;
        self.counted_until = None;
    }

    const fn new(width: usize) -> Self {
        Self {
            width,
            epoch: 0,
            streak: 0,
            refusals: 0,
            at_one: 0,
            waited_at_one: Duration::ZERO,
            counted_until: None,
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

    /// The pace with `base` as its backoff's first wait, in place of [`BACKOFF_BASE`]; the backoff
    /// stops as many first waits up as the default's does, never past [`BACKOFF_CAP`].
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
        let cap = self.base.saturating_mul(CAP_IN_BASES).min(BACKOFF_CAP);
        let full = self.base.saturating_mul(doubled).min(cap);
        let half = full / 2;
        let backoff = half + ms((self.jitter)(millis(full.saturating_sub(half))));
        hint.map_or(backoff, |hint| {
            let hint = hint.min(HINT_CAP);
            backoff.max(hint + ms((self.jitter)(millis(hint) / 4)))
        })
    }

    /// A refusal within its request's free asks of a run of `model` started at `epoch`, `in_flight`
    /// of its runs in flight then, this one among them: counted toward giving up at one at a time.
    pub fn refused(
        &mut self,
        model: &str,
        epoch: u64,
        in_flight: usize,
        refusal: &Refusal,
        now: Instant,
    ) -> Paced {
        if epoch < self.epoch(model) {
            // The slowing's own refusal: held for the lane's current backoff level, nothing counted.
            let refusals = self.lane(model).refusals.max(1);
            let wait = self.wait(refusals, refusal.hint);
            self.lane(model).hold(now + wait);
            return Paced::Again;
        }
        let refusals = self.lane(model).refusals.saturating_add(1);
        let wait = self.wait(refusals, refusal.hint);
        let lane = self.lane(model);
        let from = lane.width;
        lane.refusals = refusals;
        lane.streak = 0;
        lane.refused_at = Some(in_flight.max(1));
        let until = lane.held_to(now + wait);
        if from == 1 {
            lane.at_one += 1;
            // Only the time held already counts: the hold this refusal would set is never slept
            // on giving up.
            if lane.at_one >= GIVE_UP_REFUSALS || lane.waited_at_one >= GIVE_UP_WAIT {
                return Paced::GaveUp;
            }
            lane.count_held(now, until);
        }
        let to = (from.min(in_flight) / 2).max(1);
        lane.width = to;
        lane.epoch += 1;
        lane.hold(until);
        Paced::Slowed {
            from,
            to,
            wait: until.saturating_duration_since(now),
        }
    }

    /// A new batch: every lane's count toward giving up starts again — the counts are the batch's
    /// own, so a resume or the next round never inherits them. Widths and holds stay.
    pub fn begin_batch(&mut self) {
        for lane in self.lanes.values_mut() {
            lane.uncount();
        }
    }

    /// A refusal of `model` past its request's free asks: the lane is held for the backoff before
    /// its next start, as for any refusal, but neither slowed nor counted toward giving up — the
    /// refusal is the task's failure. The hold in force then, from `now`.
    pub fn held(&mut self, model: &str, refusal: &Refusal, now: Instant) -> Duration {
        let refusals = self.lane(model).refusals.saturating_add(1);
        let wait = self.wait(refusals, refusal.hint);
        let lane = self.lane(model);
        lane.refusals = refusals;
        lane.streak = 0;
        lane.hold(now + wait).saturating_duration_since(now)
    }

    /// A request of `model` the provider accepted: the refusals in a row end, and after a run of
    /// them the lane widens by one — `(from, to)` then. The run is one window (as many as the
    /// width), [`PROBE_WINDOWS`] of them to step up to the width the provider last refused at.
    pub fn accepted(&mut self, model: &str) -> Option<(usize, usize)> {
        let ceiling = self.ceiling.get();
        // A model never refused has no lane: it is at the ceiling already.
        let lane = self.lanes.get_mut(model)?;
        lane.refusals = 0;
        lane.uncount();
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
