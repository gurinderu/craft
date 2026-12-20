//! Pure integer AIMD rate-pacing state machine (realm `@nick/craft`, node #889).
//!
//! All timestamps and waits are expressed as monotonic `u64` ticks (milliseconds by default via
//! [`LaneConfig::milliseconds`], or microseconds via [`LaneConfig::microseconds`] when sub-ms
//! fidelity is required). Every arithmetic operation saturates so arbitrary inputs never panic.

/// Default first backoff wait in milliseconds (2 s).
pub const BACKOFF_BASE_MS: u64 = 2_000;
/// Default maximum backoff wait in milliseconds (60 s).
pub const BACKOFF_CAP_MS: u64 = 60_000;
/// Maximum backoff multiplier relative to `base_wait` (`BACKOFF_CAP_MS / BACKOFF_BASE_MS`).
pub const CAP_IN_BASES: u32 = 30;
/// Maximum trusted provider retry hint in milliseconds (120 s).
pub const HINT_CAP_MS: u64 = 120_000;
/// Consecutive counted refusals at width 1 after which the lane gives up.
pub const GIVE_UP_REFUSALS: u32 = 8;
/// Cumulative counted hold time at width 1 after which the lane gives up (10 min in ms).
pub const GIVE_UP_WAIT_MS: u64 = 600_000;
/// Free re-asks per request in a batch before refusals become task failures.
pub const FREE_ASKS_AGAIN: u32 = 3;
/// Accepted request windows required to probe back up to the width last refused at.
pub const PROBE_WINDOWS: usize = 4;

/// Configuration for one AIMD pacing lane in caller-chosen `u64` time ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneConfig {
    /// Maximum concurrent runs allowed on this lane (clamped to `>= 1`).
    pub ceiling: usize,
    /// First backoff wait in ticks.
    pub base_wait: u64,
    /// Hard cap on exponential backoff in ticks.
    pub backoff_cap: u64,
    /// Cap expressed as multiples of `base_wait`.
    pub cap_in_bases: u32,
    /// Maximum trusted provider hint in ticks.
    pub hint_cap: u64,
    /// Consecutive counted refusals at width 1 that trigger [`PaceOutcome::GaveUp`].
    pub give_up_refusals: u32,
    /// Cumulative counted wait time at width 1 that triggers [`PaceOutcome::GaveUp`].
    pub give_up_wait: u64,
    /// Accepted windows needed to step up to `refused_at`.
    pub probe_windows: usize,
}

impl LaneConfig {
    /// Standard production configuration in integer milliseconds.
    #[must_use]
    pub const fn milliseconds(ceiling: usize) -> Self {
        Self {
            ceiling: if ceiling == 0 { 1 } else { ceiling },
            base_wait: BACKOFF_BASE_MS,
            backoff_cap: BACKOFF_CAP_MS,
            cap_in_bases: CAP_IN_BASES,
            hint_cap: HINT_CAP_MS,
            give_up_refusals: GIVE_UP_REFUSALS,
            give_up_wait: GIVE_UP_WAIT_MS,
            probe_windows: PROBE_WINDOWS,
        }
    }

    /// Standard production configuration scaled to integer microseconds with custom `base_us`.
    #[must_use]
    pub const fn microseconds(ceiling: usize, base_us: u64) -> Self {
        Self {
            ceiling: if ceiling == 0 { 1 } else { ceiling },
            base_wait: base_us,
            backoff_cap: BACKOFF_CAP_MS * 1_000,
            cap_in_bases: CAP_IN_BASES,
            hint_cap: HINT_CAP_MS * 1_000,
            give_up_refusals: GIVE_UP_REFUSALS,
            give_up_wait: GIVE_UP_WAIT_MS * 1_000,
            probe_windows: PROBE_WINDOWS,
        }
    }

    /// Effective ceiling, always at least 1.
    #[must_use]
    pub const fn effective_ceiling(&self) -> usize {
        if self.ceiling == 0 { 1 } else { self.ceiling }
    }
}

/// Pure outcome of processing one rate-limit refusal within free asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceOutcome {
    /// Refusal at the current epoch slowed (or held at width 1) the lane.
    Slowed { from: usize, to: usize, wait: u64 },
    /// Refusal belonged to an earlier epoch: held, no free ask spent, nothing counted.
    Again,
    /// Refusals at width 1 exhausted the give-up budget.
    GaveUp,
}

/// Pure AIMD state for a single model lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneState {
    pub width: usize,
    pub epoch: u64,
    pub streak: usize,
    pub refusals: u32,
    pub at_one: u32,
    pub waited_at_one: u64,
    pub counted_until: Option<u64>,
    pub resume_at: Option<u64>,
    pub refused_at: Option<usize>,
}

/// Exponential backoff for the `refusals`-th consecutive refusal, jittered down to half.
///
/// `jitter(span)` must return a value in `0..=span`; values above `span` are clamped to `span`.
#[must_use]
pub fn backoff_ms(
    refusals: u32,
    base_ms: u64,
    cap_ms: u64,
    cap_in_bases: u32,
    mut jitter: impl FnMut(u64) -> u64,
) -> u64 {
    let shift = refusals.saturating_sub(1).min(16);
    let doubled = 1u64 << shift;
    let cap = base_ms.saturating_mul(u64::from(cap_in_bases)).min(cap_ms);
    let full = base_ms.saturating_mul(doubled).min(cap);
    let half = full / 2;
    let span = full.saturating_sub(half);
    let draw = jitter(span).min(span);
    half.saturating_add(draw)
}

/// Provider retry hint clamped to `hint_cap_ms` and jittered upward by up to 25%.
#[must_use]
pub fn clamp_hint_ms(hint_ms: u64, hint_cap_ms: u64, mut jitter: impl FnMut(u64) -> u64) -> u64 {
    let clamped = hint_ms.min(hint_cap_ms);
    let span = clamped / 4;
    let draw = jitter(span).min(span);
    clamped.saturating_add(draw)
}

/// Combined wait duration: the greater of exponential backoff and clamped provider hint.
#[must_use]
pub fn wait_ms(
    cfg: &LaneConfig,
    refusals: u32,
    hint_ms: Option<u64>,
    mut jitter: impl FnMut(u64) -> u64,
) -> u64 {
    let backoff = backoff_ms(
        refusals,
        cfg.base_wait,
        cfg.backoff_cap,
        cfg.cap_in_bases,
        &mut jitter,
    );
    match hint_ms {
        None => backoff,
        Some(hint) => backoff.max(clamp_hint_ms(hint, cfg.hint_cap, jitter)),
    }
}

impl LaneState {
    /// Creates a fresh lane with `width` clamped to `1..=ceiling.max(1)`.
    #[must_use]
    pub const fn new(width: usize, ceiling: usize) -> Self {
        let cap = if ceiling == 0 { 1 } else { ceiling };
        let clamped = if width < 1 {
            1
        } else if width > cap {
            cap
        } else {
            width
        };
        Self {
            width: clamped,
            epoch: 0,
            streak: 0,
            refusals: 0,
            at_one: 0,
            waited_at_one: 0,
            counted_until: None,
            resume_at: None,
            refused_at: None,
        }
    }

    /// The end timestamp if a hold to `until` is applied (never shortens an existing hold).
    #[must_use]
    pub fn held_to(&self, until: u64) -> u64 {
        self.resume_at.map_or(until, |at| at.max(until))
    }

    /// Monotonically extends `resume_at` to at least `until` and returns the effective hold end.
    pub fn hold(&mut self, until: u64) -> u64 {
        let at = self.held_to(until);
        self.resume_at = Some(at);
        at
    }

    /// Adds only the uncounted portion of `[now, until]` to `waited_at_one`.
    pub fn count_held(&mut self, now: u64, until: u64) {
        let from = self.counted_until.map_or(now, |at| at.max(now));
        let added = until.saturating_sub(from);
        self.waited_at_one = self.waited_at_one.saturating_add(added);
        self.counted_until = Some(until.max(from));
    }

    /// Resets per-batch give-up counters while preserving width and active holds.
    pub const fn uncount(&mut self) {
        self.at_one = 0;
        self.waited_at_one = 0;
        self.counted_until = None;
    }

    /// Shifts stored timestamps forward by `delta` when the caller's time origin moves earlier.
    pub fn shift_origin(&mut self, delta: u64) {
        if let Some(at) = self.resume_at.as_mut() {
            *at = at.saturating_add(delta);
        }
        if let Some(at) = self.counted_until.as_mut() {
            *at = at.saturating_add(delta);
        }
    }

    /// Processes a refusal within free asks for a request started at `epoch`.
    pub fn on_refusal(
        &mut self,
        cfg: &LaneConfig,
        epoch: u64,
        in_flight: usize,
        hint: Option<u64>,
        now: u64,
        jitter: impl FnMut(u64) -> u64,
    ) -> PaceOutcome {
        if epoch < self.epoch {
            let refusals = self.refusals.max(1);
            let wait = wait_ms(cfg, refusals, hint, jitter);
            self.hold(now.saturating_add(wait));
            return PaceOutcome::Again;
        }
        let refusals = self.refusals.saturating_add(1);
        let wait = wait_ms(cfg, refusals, hint, jitter);
        let from = self.width.clamp(1, cfg.effective_ceiling());
        self.width = from;
        self.refusals = refusals;
        self.streak = 0;
        self.refused_at = Some(in_flight.max(1));
        let until = self.held_to(now.saturating_add(wait));
        if from == 1 {
            self.at_one = self.at_one.saturating_add(1);
            if self.at_one >= cfg.give_up_refusals || self.waited_at_one >= cfg.give_up_wait {
                return PaceOutcome::GaveUp;
            }
            self.count_held(now, until);
        }
        let to = (from.min(in_flight) / 2).max(1);
        self.width = to;
        self.epoch = self.epoch.saturating_add(1);
        self.hold(until);
        PaceOutcome::Slowed {
            from,
            to,
            wait: until.saturating_sub(now),
        }
    }

    /// Processes a refusal past free asks: holds the lane without slowing or counting give-up.
    pub fn on_held(
        &mut self,
        cfg: &LaneConfig,
        hint: Option<u64>,
        now: u64,
        jitter: impl FnMut(u64) -> u64,
    ) -> u64 {
        let refusals = self.refusals.saturating_add(1);
        let wait = wait_ms(cfg, refusals, hint, jitter);
        self.refusals = refusals;
        self.streak = 0;
        self.hold(now.saturating_add(wait)).saturating_sub(now)
    }

    /// Processes an accepted request; returns `Some((from, to))` when the lane widens by one.
    pub fn on_accept(&mut self, cfg: &LaneConfig) -> Option<(usize, usize)> {
        self.refusals = 0;
        self.uncount();
        let ceiling = cfg.effective_ceiling();
        let from = self.width.clamp(1, ceiling);
        self.width = from;
        if from >= ceiling {
            return None;
        }
        self.streak = self.streak.saturating_add(1);
        let probing = self.refused_at == Some(from.saturating_add(1));
        let run = if probing {
            from.saturating_mul(cfg.probe_windows.max(1))
        } else {
            from
        };
        if self.streak < run {
            return None;
        }
        let to = from.saturating_add(1).min(ceiling);
        self.width = to;
        self.streak = 0;
        Some((from, to))
    }
}

#[cfg(test)]
#[path = "pace_proptests.rs"]
mod proptests;
