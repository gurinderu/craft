//! Kani proof harnesses for `craft_kernel::pace`.

use craft_kernel::pace::{LaneConfig, LaneState};

use crate::specs::pace as spec;

fn any_config() -> LaneConfig {
    let ceiling: usize = kani::any();
    kani::assume((1..=64).contains(&ceiling));
    LaneConfig::milliseconds(ceiling)
}

fn any_lane(cfg: &LaneConfig) -> LaneState {
    let width: usize = kani::any();
    kani::assume(width >= 1 && width <= cfg.effective_ceiling());
    LaneState {
        width,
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

fn bounded_jitter(span: u64) -> u64 {
    let draw: u64 = kani::any();
    kani::assume(draw <= span);
    draw
}

#[kani::proof]
fn prove_width_in_bounds_on_refusal() {
    let cfg = any_config();
    let mut lane = any_lane(&cfg);
    let epoch: u64 = kani::any();
    let in_flight: usize = kani::any();
    let hint: Option<u64> = kani::any();
    let now: u64 = kani::any();

    let _ = lane.on_refusal(&cfg, epoch, in_flight, hint, now, bounded_jitter);
    assert!(spec::width_in_bounds(&lane, &cfg));
}

#[kani::proof]
fn prove_width_in_bounds_on_accept() {
    let cfg = any_config();
    let mut lane = any_lane(&cfg);

    let _ = lane.on_accept(&cfg);
    assert!(spec::width_in_bounds(&lane, &cfg));
}

#[kani::proof]
fn prove_hold_is_monotonic() {
    let cfg = any_config();
    let mut lane = any_lane(&cfg);
    let old_resume = lane.resume_at;
    let until: u64 = kani::any();

    let _ = lane.hold(until);
    assert!(spec::hold_is_monotonic(old_resume, lane.resume_at));
}

#[kani::proof]
fn prove_counted_wait_no_double_count() {
    let cfg = any_config();
    let mut lane = any_lane(&cfg);
    let old_until = lane.counted_until;
    let old_waited = lane.waited_at_one;
    let now: u64 = kani::any();
    let until: u64 = kani::any();

    lane.count_held(now, until);
    assert!(spec::counted_wait_no_double_count(
        old_until,
        old_waited,
        lane.counted_until,
        lane.waited_at_one,
        now,
        until,
    ));
}

#[kani::proof]
fn prove_stale_epoch_preserves_budget() {
    let cfg = any_config();
    let mut lane = any_lane(&cfg);
    let before = lane;
    let epoch: u64 = kani::any();
    kani::assume(epoch < before.epoch);
    let in_flight: usize = kani::any();
    let hint: Option<u64> = kani::any();
    let now: u64 = kani::any();

    let outcome = lane.on_refusal(&cfg, epoch, in_flight, hint, now, bounded_jitter);
    assert!(spec::stale_epoch_preserves_budget(
        &before, &lane, epoch, outcome
    ));
}

#[kani::proof]
fn prove_give_up_soundness() {
    let cfg = any_config();
    let mut lane = any_lane(&cfg);
    kani::assume(lane.width == 1);
    let before = lane;
    let epoch: u64 = kani::any();
    kani::assume(epoch >= before.epoch);
    let in_flight: usize = kani::any();
    let hint: Option<u64> = kani::any();
    let now: u64 = kani::any();

    let outcome = lane.on_refusal(&cfg, epoch, in_flight, hint, now, bounded_jitter);
    assert!(spec::give_up_soundness(&before, &cfg, epoch, outcome));
}
