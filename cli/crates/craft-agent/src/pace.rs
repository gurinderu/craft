//! How many runs of one model a batch keeps in flight against a provider that refuses for its
//! request rate (realm @nick/craft, node #889).
//!
//! Additive increase, multiplicative decrease, one lane per model: all pure state transitions and
//! backoff/hold/give-up arithmetic live in [`craft_kernel::pace`]; this module maps model names and
//! `tokio::time::Instant` timestamps onto per-model [`LaneState`] instances.

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};
use std::num::NonZeroUsize;
use std::time::Duration;

use craft_kernel::pace::{self as kernel, LaneConfig, LaneState, PaceOutcome};
use tokio::time::Instant;

/// The first wait of a backoff; each refusal in a row doubles it.
pub const BACKOFF_BASE: Duration = Duration::from_millis(kernel::BACKOFF_BASE_MS);
/// The longest wait of a backoff.
pub const BACKOFF_CAP: Duration = Duration::from_millis(kernel::BACKOFF_CAP_MS);
/// How many first waits the longest wait of a backoff is: [`BACKOFF_CAP`] over [`BACKOFF_BASE`].
#[cfg(test)]
const CAP_IN_BASES: u32 = kernel::CAP_IN_BASES;
/// The longest wait a provider's hint is trusted for: a longer one is a usage limit's, not a
/// rate's, and is cut to this.
pub const HINT_CAP: Duration = Duration::from_millis(kernel::HINT_CAP_MS);
/// Refusals in a row at one run at a time after which the pace gives up.
pub const GIVE_UP_REFUSALS: u32 = kernel::GIVE_UP_REFUSALS;
/// The time a lane was held for its counted refusals at one run at a time — each stretch once,
/// counted per batch and reset by an accepted request: the counted refusal that comes once it
/// reaches this gives up.
pub const GIVE_UP_WAIT: Duration = Duration::from_millis(kernel::GIVE_UP_WAIT_MS);
/// How many refusals of one request in one batch are asked again at no attempt.
pub const FREE_ASKS_AGAIN: u32 = kernel::FREE_ASKS_AGAIN;
/// How many windows of accepted requests widen a lane to the width it was last refused at.
#[cfg(test)]
const PROBE_WINDOWS: usize = kernel::PROBE_WINDOWS;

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
    /// A refusal within free asks at the lane's current rate.
    Slowed {
        from: usize,
        to: usize,
        wait: Duration,
    },
    /// The run started before the lane last slowed: held, no free ask used, nothing counted.
    Again,
    /// Refusals within free asks past the bound at one run at a time: caller stops the run.
    GaveUp,
}

/// The pace of a batch: a lane per model, each at most `ceiling` wide.
#[derive(Debug, Clone)]
pub struct Pace {
    ceiling: NonZeroUsize,
    lanes: HashMap<String, LaneState>,
    /// Earliest timestamp observed by this pace; all lane timestamps are microseconds past it.
    origin: Option<Instant>,
    /// A number from 0 to the one given, both included: how a wait is jittered (in milliseconds).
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

/// `d` in whole microseconds, saturated.
fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

/// Adapts the millisecond-granularity `jitter` callback to microsecond spans.
fn jitter_us(jitter: fn(u64) -> u64) -> impl FnMut(u64) -> u64 {
    move |span_us| jitter(span_us / 1_000).saturating_mul(1_000)
}

impl Pace {
    /// Every lane at `ceiling`.
    #[must_use]
    pub fn new(ceiling: NonZeroUsize) -> Self {
        Self {
            ceiling,
            lanes: HashMap::new(),
            origin: None,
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
            pace.lanes
                .insert(model, LaneState::new(width, ceiling.get()));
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
        let orig = self.origin?;
        self.lanes
            .get(model)
            .and_then(|l| l.resume_at)
            .map(|at| orig + Duration::from_micros(at))
            .filter(|at| *at > now)
    }

    fn lane_config(&self) -> LaneConfig {
        LaneConfig::microseconds(self.ceiling.get(), micros(self.base))
    }

    fn ticks_at(&mut self, now: Instant) -> u64 {
        match self.origin {
            None => {
                self.origin = Some(now);
                0
            }
            Some(orig) if now >= orig => micros(now.saturating_duration_since(orig)),
            Some(orig) => {
                let shift = micros(orig.saturating_duration_since(now));
                self.origin = Some(now);
                for lane in self.lanes.values_mut() {
                    lane.shift_origin(shift);
                }
                0
            }
        }
    }

    fn lane(&mut self, model: &str) -> &mut LaneState {
        let ceiling = self.ceiling.get();
        self.lanes
            .entry(model.to_owned())
            .or_insert_with(|| LaneState::new(ceiling, ceiling))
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
        let now_us = self.ticks_at(now);
        let cfg = self.lane_config();
        let jitter = self.jitter;
        let hint_us = refusal.hint.map(micros);
        let outcome =
            self.lane(model)
                .on_refusal(&cfg, epoch, in_flight, hint_us, now_us, jitter_us(jitter));
        match outcome {
            PaceOutcome::Slowed { from, to, wait } => Paced::Slowed {
                from,
                to,
                wait: Duration::from_micros(wait),
            },
            PaceOutcome::Again => Paced::Again,
            PaceOutcome::GaveUp => Paced::GaveUp,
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
        let now_us = self.ticks_at(now);
        let cfg = self.lane_config();
        let jitter = self.jitter;
        let hint_us = refusal.hint.map(micros);
        let wait = self
            .lane(model)
            .on_held(&cfg, hint_us, now_us, jitter_us(jitter));
        Duration::from_micros(wait)
    }

    /// A request of `model` the provider accepted: the refusals in a row end, and after a run of
    /// them the lane widens by one — `(from, to)` then.
    pub fn accepted(&mut self, model: &str) -> Option<(usize, usize)> {
        let cfg = self.lane_config();
        self.lanes.get_mut(model)?.on_accept(&cfg)
    }
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
