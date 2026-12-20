//! Formal specification predicates for `craft_kernel::pace`.

use craft_kernel::pace::{LaneConfig, LaneState, PaceOutcome};

/// Lane concurrency width always stays within `1..=ceiling`.
#[must_use]
pub const fn width_in_bounds(state: &LaneState, cfg: &LaneConfig) -> bool {
    let ceiling = cfg.effective_ceiling();
    state.width >= 1 && state.width <= ceiling
}

/// Applying a hold never shortens a previously recorded `resume_at` timestamp.
#[must_use]
pub const fn hold_is_monotonic(old_resume_at: Option<u64>, new_resume_at: Option<u64>) -> bool {
    match (old_resume_at, new_resume_at) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(old), Some(new)) => new >= old,
    }
}

/// Counting a hold stretch `[now, until]` monotonically advances `counted_until` and adds only
/// the uncounted tail lying past `max(old_counted_until, now)`.
#[must_use]
pub const fn counted_wait_no_double_count(
    old_counted_until: Option<u64>,
    old_waited: u64,
    new_counted_until: Option<u64>,
    new_waited: u64,
    now: u64,
    until: u64,
) -> bool {
    let from = match old_counted_until {
        None => now,
        Some(prev) => {
            if prev > now {
                prev
            } else {
                now
            }
        }
    };
    let expected_added = until.saturating_sub(from);
    let expected_waited = old_waited.saturating_add(expected_added);
    let expected_until = if until > from { until } else { from };
    let until_monotonic = match (old_counted_until, new_counted_until) {
        (None, Some(new)) => new == expected_until,
        (Some(old), Some(new)) => new >= old && new == expected_until,
        (_, None) => false,
    };
    until_monotonic && new_waited == expected_waited && new_waited >= old_waited
}

/// A refusal from an earlier epoch (`epoch < before.epoch`) never slows the lane, never advances
/// `epoch`, never spends give-up counters, and never shortens an existing hold.
#[must_use]
pub const fn stale_epoch_preserves_budget(
    before: &LaneState,
    after: &LaneState,
    epoch: u64,
    outcome: PaceOutcome,
) -> bool {
    if epoch >= before.epoch {
        return true;
    }
    matches!(outcome, PaceOutcome::Again)
        && after.width == before.width
        && after.epoch == before.epoch
        && after.at_one == before.at_one
        && after.waited_at_one == before.waited_at_one
        && hold_is_monotonic(before.resume_at, after.resume_at)
}

/// A current-epoch refusal at width 1 gives up once consecutive refusals or cumulative counted
/// wait reach the configured thresholds.
#[must_use]
pub const fn give_up_soundness(
    before: &LaneState,
    cfg: &LaneConfig,
    epoch: u64,
    outcome: PaceOutcome,
) -> bool {
    if epoch < before.epoch || before.width != 1 {
        return true;
    }
    let threshold_reached = before.at_one.saturating_add(1) >= cfg.give_up_refusals
        || before.waited_at_one >= cfg.give_up_wait;
    if threshold_reached {
        matches!(outcome, PaceOutcome::GaveUp)
    } else {
        matches!(outcome, PaceOutcome::Slowed { .. })
    }
}
