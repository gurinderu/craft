//! What `craft_kernel::pace` must do with a lane (realm `@nick/craft`, node #889). Each
//! specification judges the whole state after a step: a field it does not name must not have moved.

use craft_kernel::pace::{LaneConfig, LaneState, PaceOutcome};

/// One refusal as the lane is told of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    /// The lane's epoch when the refused run started.
    pub epoch: u64,
    pub in_flight: usize,
    pub hint: Option<u64>,
    pub now: u64,
}

fn narrow(wide: u128) -> u64 {
    u64::try_from(wide).unwrap_or(u64::MAX)
}

/// The lane's width as its config allows it: a ceiling of none is one.
fn width_within(cfg: &LaneConfig, width: usize) -> usize {
    width.min(cfg.ceiling).max(1)
}

/// Production's lane, in microseconds: a ceiling of at least one, a backoff of at most a minute and
/// thirty first waits, a hint trusted for two minutes, giving up after eight refusals or ten minutes
/// held, four windows to step back up to the width last refused at.
#[must_use]
pub const fn production_config(ceiling: usize, base_us: u64) -> LaneConfig {
    LaneConfig {
        ceiling: if ceiling > 1 { ceiling } else { 1 },
        base_wait: base_us,
        backoff_cap: 60_000_000,
        cap_in_bases: 30,
        hint_cap: 120_000_000,
        give_up_refusals: 8,
        give_up_wait: 600_000_000,
        probe_windows: 4,
    }
}

/// `least` and what the jitter draws for `span` over it, cut at the whole span.
fn drawn(least: u64, span: u64, jitter: impl FnOnce(u64) -> u64) -> u64 {
    let most = least.saturating_add(span);
    least.saturating_add(jitter(span)).min(most)
}

/// A backoff: the first wait doubled per refusal in a row after the first, at most sixteen times,
/// cut at both caps. Half of it always stands; the jitter is asked how much of the rest does.
#[must_use]
pub fn backoff(cfg: &LaneConfig, refusals: u32, jitter: impl FnOnce(u64) -> u64) -> u64 {
    let doublings = refusals.clamp(1, 17) - 1;
    let base = u128::from(cfg.base_wait);
    let full = (base << doublings)
        .min(base * u128::from(cfg.cap_in_bases))
        .min(u128::from(cfg.backoff_cap));
    let most = narrow(full);
    drawn(most / 2, most - most / 2, jitter)
}

/// A provider's hint: what it asked up to the cap, and over it what the jitter draws of a quarter of
/// that.
#[must_use]
pub fn hinted(cfg: &LaneConfig, hint: u64, jitter: impl FnOnce(u64) -> u64) -> u64 {
    let least = hint.min(cfg.hint_cap);
    drawn(least, least / 4, jitter)
}

/// The longer of the backoff and the hint, each with a draw of its own: the backoff's from the
/// jitter's first answer, the hint's from its second.
#[must_use]
pub fn wait(
    cfg: &LaneConfig,
    refusals: u32,
    hint: Option<u64>,
    mut jitter: impl FnMut(u64) -> u64,
) -> u64 {
    let backoff = backoff(cfg, refusals, &mut jitter);
    hint.map_or(backoff, |hint| backoff.max(hinted(cfg, hint, jitter)))
}

/// A jitter for the tests on these specifications.
///
/// Its first two answers are `parts` of the span asked for, in two-hundredths: the whole span at 200,
/// over it above, and the most there is at 255. Any later answer is none. So a wait that asked for
/// another span, or once more before a draw it uses, comes out different.
pub fn jitter_of(parts: [u8; 2]) -> impl FnMut(u64) -> u64 {
    let mut turns = parts.into_iter();
    move |span| match turns.next().unwrap_or(0) {
        u8::MAX => u64::MAX,
        part => narrow(u128::from(span) * u128::from(part) / 200),
    }
}

/// A lane starts within its ceiling with nothing counted and nothing held.
#[must_use]
pub fn new_is_exact(width: usize, cfg: &LaneConfig, lane: &LaneState) -> bool {
    *lane
        == LaneState {
            width: width_within(cfg, width),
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

/// At least one run and at most the ceiling.
#[must_use]
pub fn width_in_bounds(lane: &LaneState, cfg: &LaneConfig) -> bool {
    lane.width >= 1 && lane.width <= cfg.ceiling.max(1)
}

/// A hold lasts to the later of the one in force and `until`, says so, and moves nothing else.
#[must_use]
pub fn hold_is_exact(before: &LaneState, until: u64, after: &LaneState, said: u64) -> bool {
    let end = before.resume_at.unwrap_or(0).max(until);
    said == end
        && *after
            == LaneState {
                resume_at: Some(end),
                ..*before
            }
}

/// The held time counted toward giving up grows by what of `[now, until]` no earlier count reached.
#[must_use]
pub fn count_is_exact(before: &LaneState, now: u64, until: u64, after: &LaneState) -> bool {
    *after == counted(*before, now, until)
}

fn counted(lane: LaneState, now: u64, until: u64) -> LaneState {
    let from = lane.counted_until.unwrap_or(0).max(now);
    LaneState {
        waited_at_one: lane
            .waited_at_one
            .saturating_add(until.saturating_sub(from)),
        counted_until: Some(from.max(until)),
        ..lane
    }
}

/// The counts toward giving up start again; the width and the hold stay.
#[must_use]
pub fn uncount_is_exact(before: &LaneState, after: &LaneState) -> bool {
    *after
        == LaneState {
            at_one: 0,
            waited_at_one: 0,
            counted_until: None,
            ..*before
        }
}

/// Both instants the lane keeps move by `delta`, and nothing else does.
#[must_use]
pub fn shift_is_exact(before: &LaneState, delta: u64, after: &LaneState) -> bool {
    *after
        == LaneState {
            resume_at: before.resume_at.map(|at| at.saturating_add(delta)),
            counted_until: before.counted_until.map(|at| at.saturating_add(delta)),
            ..*before
        }
}

/// The end of the hold in force after a wait begun at `now`: never before the one in force already.
fn held_until(before: &LaneState, now: u64, wait: u64) -> u64 {
    before.resume_at.unwrap_or(0).max(now.saturating_add(wait))
}

/// A refusal within its request's free asks. One of a run started before the lane last slowed only
/// holds it. One at the lane's rate halves what was in flight, or, at one run at a time, gives up
/// once the refusals or the time held for them reach their bound; above one it never gives up. `jitter`
/// answers as the one the lane was given did, from its first ask.
#[must_use]
pub fn refusal_is_exact(
    before: &LaneState,
    cfg: &LaneConfig,
    refused: Refused,
    after: &LaneState,
    outcome: PaceOutcome,
    jitter: impl FnMut(u64) -> u64,
) -> bool {
    let Refused {
        epoch,
        in_flight,
        hint,
        now,
    } = refused;
    if epoch < before.epoch {
        let end = held_until(before, now, wait(cfg, before.refusals, hint, jitter));
        return outcome == PaceOutcome::Again
            && *after
                == LaneState {
                    resume_at: Some(end),
                    ..*before
                };
    }
    let from = width_within(cfg, before.width);
    let mut expected = LaneState {
        width: from,
        streak: 0,
        refusals: before.refusals.saturating_add(1),
        refused_at: Some(in_flight.max(1)),
        ..*before
    };
    if from == 1 {
        expected.at_one = before.at_one.saturating_add(1);
        if expected.at_one >= cfg.give_up_refusals || before.waited_at_one >= cfg.give_up_wait {
            return outcome == PaceOutcome::GaveUp && *after == expected;
        }
    }
    let end = held_until(before, now, wait(cfg, expected.refusals, hint, jitter));
    if from == 1 {
        expected = counted(expected, now, end);
    }
    let to = (from.min(in_flight) / 2).max(1);
    expected.width = to;
    expected.epoch = before.epoch.saturating_add(1);
    expected.resume_at = Some(end);
    *after == expected
        && outcome
            == PaceOutcome::Slowed {
                from,
                to,
                wait: end.saturating_sub(now),
            }
}

/// A refusal past the free asks: the lane is held and says for how long, neither slowed nor counted
/// toward giving up. `jitter` answers as the one the lane was given did, from its first ask.
#[must_use]
pub fn held_is_exact(
    before: &LaneState,
    cfg: &LaneConfig,
    hint: Option<u64>,
    now: u64,
    after: &LaneState,
    said: u64,
    jitter: impl FnMut(u64) -> u64,
) -> bool {
    let refusals = before.refusals.saturating_add(1);
    let end = held_until(before, now, wait(cfg, refusals, hint, jitter));
    said == end.saturating_sub(now)
        && *after
            == LaneState {
                refusals,
                streak: 0,
                resume_at: Some(end),
                ..*before
            }
}

/// An accepted request ends the refusals in a row and the counts toward giving up, and widens the
/// lane by one, never past its ceiling, once a window of them came — `probe_windows` windows to step
/// up to the width last refused at.
#[must_use]
pub fn accept_is_exact(
    before: &LaneState,
    cfg: &LaneConfig,
    after: &LaneState,
    widened: Option<(usize, usize)>,
) -> bool {
    let from = width_within(cfg, before.width);
    let mut expected = LaneState {
        width: from,
        refusals: 0,
        at_one: 0,
        waited_at_one: 0,
        counted_until: None,
        ..*before
    };
    let mut says = None;
    if from < cfg.ceiling {
        let to = from + 1;
        let window = if before.refused_at == Some(to) {
            from.saturating_mul(cfg.probe_windows.max(1))
        } else {
            from
        };
        let streak = before.streak.saturating_add(1);
        if streak >= window {
            expected.width = to;
            expected.streak = 0;
            says = Some((from, to));
        } else {
            expected.streak = streak;
        }
    }
    *after == expected && widened == says
}
