//! `craft_kernel::pace`: one step from any lane state, so every sequence of steps with it. The
//! config is production's with any ceiling, none among them, and any first wait; jitter answers
//! anything, above its span too.
//!
//! A backoff multiplies any first wait by any doubling, which costs the solver minutes, so it is
//! proved once: `wait_ms` by itself, over every input, never leaves the bounds its specification
//! names. The steps that wait are then proved with [`any_wait_in_bounds`] in its place, which may
//! answer anything within those bounds — whatever `wait_ms` answers among it.

use craft_kernel::pace::{LaneConfig, LaneState, backoff_ms, clamp_hint_ms, wait_ms};

use crate::specs::pace as spec;

fn any_config() -> LaneConfig {
    LaneConfig {
        ceiling: kani::any(),
        ..LaneConfig::microseconds(1, kani::any())
    }
}

fn any_lane() -> LaneState {
    LaneState {
        width: kani::any(),
        epoch: kani::any(),
        streak: kani::any(),
        refusals: kani::any(),
        at_one: kani::any(),
        waited_at_one: kani::any(),
        counted_until: kani::any(),
        resume_at: kani::any(),
        refused_at: kani::any(),
    }
}

fn any_jitter(_span: u64) -> u64 {
    kani::any()
}

#[kani::proof]
fn the_production_config_is_the_one_written_out() {
    let (ceiling, base_us) = (kani::any(), kani::any());
    let cfg = LaneConfig::microseconds(ceiling, base_us);
    assert!(cfg == spec::production_config(ceiling, base_us));
}

#[kani::proof]
fn a_new_lane_is_within_its_ceiling() {
    let (cfg, width) = (any_config(), kani::any());
    let lane = LaneState::new(width, cfg.ceiling);
    assert!(spec::new_is_exact(width, &cfg, &lane));
}

#[kani::proof]
#[kani::solver(kissat)]
fn a_backoff_reaches_both_its_bounds_and_passes_neither() {
    let (cfg, refusals) = (any_config(), kani::any());
    let backoff = |jitter: fn(u64) -> u64| {
        backoff_ms(
            refusals,
            cfg.base_wait,
            cfg.backoff_cap,
            cfg.cap_in_bases,
            jitter,
        )
    };
    let bounds = spec::backoff_bounds(&cfg, refusals);
    assert!(backoff(|_| 0) == bounds.least);
    assert!(backoff(|_| u64::MAX) == bounds.most);
    let any = backoff(any_jitter);
    assert!(bounds.least <= any && any <= bounds.most);
}

#[kani::proof]
fn a_hint_reaches_both_its_bounds_and_passes_neither() {
    let (cfg, hint) = (any_config(), kani::any());
    let bounds = spec::hint_bounds(&cfg, hint);
    assert!(clamp_hint_ms(hint, cfg.hint_cap, |_| 0) == bounds.least);
    assert!(clamp_hint_ms(hint, cfg.hint_cap, |_| u64::MAX) == bounds.most);
    let any = clamp_hint_ms(hint, cfg.hint_cap, any_jitter);
    assert!(bounds.least <= any && any <= bounds.most);
}

#[kani::proof]
#[kani::solver(kissat)]
fn a_wait_never_leaves_its_bounds() {
    let (cfg, refusals, hint) = (any_config(), kani::any(), kani::any());
    let bounds = spec::wait_bounds(&cfg, refusals, hint);
    let wait = wait_ms(&cfg, refusals, hint, any_jitter);
    assert!(bounds.least <= wait && wait <= bounds.most);
}

/// Stands for `wait_ms` in the steps below: any answer `a_wait_never_leaves_its_bounds` allows it.
fn any_wait_in_bounds(
    cfg: &LaneConfig,
    refusals: u32,
    hint: Option<u64>,
    _jitter: impl FnMut(u64) -> u64,
) -> u64 {
    let bounds = spec::wait_bounds(cfg, refusals, hint);
    let wait = kani::any();
    kani::assume(bounds.least <= wait && wait <= bounds.most);
    wait
}

#[kani::proof]
fn a_hold_is_never_shortened() {
    let before = any_lane();
    let (mut lane, until) = (before, kani::any());
    let said = lane.hold(until);
    assert!(spec::hold_is_exact(&before, until, &lane, said));
}

#[kani::proof]
fn held_time_is_counted_once() {
    let before = any_lane();
    let (mut lane, now, until) = (before, kani::any(), kani::any());
    lane.count_held(now, until);
    assert!(spec::count_is_exact(&before, now, until, &lane));
}

#[kani::proof]
fn a_new_batch_forgets_the_counts_alone() {
    let before = any_lane();
    let mut lane = before;
    lane.uncount();
    assert!(spec::uncount_is_exact(&before, &lane));
}

#[kani::proof]
fn an_earlier_origin_moves_both_instants() {
    let before = any_lane();
    let (mut lane, delta) = (before, kani::any());
    lane.shift_origin(delta);
    assert!(spec::shift_is_exact(&before, delta, &lane));
}

/// A refusal at `epoch`, judged whole.
fn refuse(before: LaneState, cfg: &LaneConfig, epoch: u64) {
    let refused = spec::Refused {
        epoch,
        in_flight: kani::any(),
        hint: kani::any(),
        now: kani::any(),
    };
    let mut lane = before;
    let outcome = lane.on_refusal(
        cfg,
        epoch,
        refused.in_flight,
        refused.hint,
        refused.now,
        any_jitter,
    );
    assert!(spec::refusal_is_exact(
        &before, cfg, refused, &lane, outcome
    ));
    assert!(epoch < before.epoch || spec::width_in_bounds(&lane, cfg));
}

#[kani::proof]
#[kani::stub(craft_kernel::pace::wait_ms, any_wait_in_bounds)]
fn a_refusal_of_an_earlier_epoch_only_holds() {
    let (before, epoch) = (any_lane(), kani::any());
    kani::assume(epoch < before.epoch);
    refuse(before, &any_config(), epoch);
}

#[kani::proof]
#[kani::stub(craft_kernel::pace::wait_ms, any_wait_in_bounds)]
fn a_refusal_at_the_lanes_rate_slows_it_or_gives_up() {
    let (before, epoch) = (any_lane(), kani::any());
    kani::assume(epoch >= before.epoch);
    refuse(before, &any_config(), epoch);
}

#[kani::proof]
#[kani::stub(craft_kernel::pace::wait_ms, any_wait_in_bounds)]
fn a_refusal_past_the_free_asks_only_holds() {
    let (cfg, before) = (any_config(), any_lane());
    let (mut lane, hint, now) = (before, kani::any(), kani::any());
    let said = lane.on_held(&cfg, hint, now, any_jitter);
    assert!(spec::held_is_exact(&before, &cfg, hint, now, &lane, said));
}

#[kani::proof]
fn an_accepted_request_widens_by_one_after_its_windows() {
    let (cfg, before) = (any_config(), any_lane());
    let mut lane = before;
    let widened = lane.on_accept(&cfg);
    assert!(spec::accept_is_exact(&before, &cfg, &lane, widened));
    assert!(spec::width_in_bounds(&lane, &cfg));
}
