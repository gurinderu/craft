//! `craft_kernel::pace`: one step from any lane state, so every sequence of steps with it. The
//! config is production's with any ceiling, none among them, and any first wait; jitter answers
//! anything, above its span too ([`mixed_jitter`]).
//!
//! A backoff multiplies any first wait by any doubling, which costs the solver, so it is proved
//! once: `wait_ms` by itself, over every input, is the wait its specification names
//! (`a_wait_is_the_longer_of_its_two`). The steps that wait are then proved with that specification
//! in its place, asking the jitter the step hands over: a step that handed over another is caught.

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

/// The jitter that answers its first ask with `draws[0]` and its second with `draws[1]`, each mixed
/// with the span asked for, and any later one with the span alone. Over all `draws` that is every pair
/// of answers to the two spans a wait should ask for; an ask for another span, or in another turn, is
/// answered otherwise by some.
fn mixed_jitter(draws: [u64; 2]) -> impl FnMut(u64) -> u64 {
    let mut asked = 0;
    move |span| {
        let draw = if asked < 2 { draws[asked] } else { 0 };
        asked += 1;
        draw ^ span
    }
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
fn a_backoff_is_its_half_and_the_draw() {
    let (cfg, refusals, draws) = (any_config(), kani::any(), kani::any());
    let backoff = backoff_ms(
        refusals,
        cfg.base_wait,
        cfg.backoff_cap,
        cfg.cap_in_bases,
        mixed_jitter(draws),
    );
    assert!(backoff == spec::backoff(&cfg, refusals, mixed_jitter(draws)));
}

#[kani::proof]
fn a_hint_is_what_was_asked_and_the_draw() {
    let (cfg, hint, draws) = (any_config(), kani::any(), kani::any());
    let hinted = clamp_hint_ms(hint, cfg.hint_cap, mixed_jitter(draws));
    assert!(hinted == spec::hinted(&cfg, hint, mixed_jitter(draws)));
}

#[kani::proof]
#[kani::solver(kissat)]
fn a_wait_is_the_longer_of_its_two() {
    let (cfg, refusals, hint, draws) = (any_config(), kani::any(), kani::any(), kani::any());
    let wait = wait_ms(&cfg, refusals, hint, mixed_jitter(draws));
    assert!(wait == spec::wait(&cfg, refusals, hint, mixed_jitter(draws)));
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
    let draws = kani::any();
    let mut lane = before;
    let outcome = lane.on_refusal(
        cfg,
        epoch,
        refused.in_flight,
        refused.hint,
        refused.now,
        mixed_jitter(draws),
    );
    assert!(spec::refusal_is_exact(
        &before,
        cfg,
        refused,
        &lane,
        outcome,
        mixed_jitter(draws)
    ));
    assert!(epoch < before.epoch || spec::width_in_bounds(&lane, cfg));
}

#[kani::proof]
#[kani::stub(craft_kernel::pace::wait_ms, spec::wait)]
fn a_refusal_of_an_earlier_epoch_only_holds() {
    let (before, epoch) = (any_lane(), kani::any());
    kani::assume(epoch < before.epoch);
    refuse(before, &any_config(), epoch);
}

#[kani::proof]
#[kani::stub(craft_kernel::pace::wait_ms, spec::wait)]
fn a_refusal_at_the_lanes_rate_slows_it_or_gives_up() {
    let (before, epoch) = (any_lane(), kani::any());
    kani::assume(epoch >= before.epoch);
    refuse(before, &any_config(), epoch);
}

#[kani::proof]
#[kani::stub(craft_kernel::pace::wait_ms, spec::wait)]
fn a_refusal_past_the_free_asks_only_holds() {
    let (cfg, before) = (any_config(), any_lane());
    let (mut lane, hint, now, draws) = (before, kani::any(), kani::any(), kani::any());
    let said = lane.on_held(&cfg, hint, now, mixed_jitter(draws));
    assert!(spec::held_is_exact(
        &before,
        &cfg,
        hint,
        now,
        &lane,
        said,
        mixed_jitter(draws)
    ));
}

#[kani::proof]
fn an_accepted_request_widens_by_one_after_its_windows() {
    let (cfg, before) = (any_config(), any_lane());
    let mut lane = before;
    let widened = lane.on_accept(&cfg);
    assert!(spec::accept_is_exact(&before, &cfg, &lane, widened));
    assert!(spec::width_in_bounds(&lane, &cfg));
}
