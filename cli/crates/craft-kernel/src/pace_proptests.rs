use proptest::prelude::*;

use super::*;
use crate::specs::pace as spec;

/// One step of a lane's life; every wait's jitter answers `jitter`, above its span too.
#[derive(Debug, Clone, Copy)]
enum PaceOp {
    Refuse {
        behind: u64,
        in_flight: usize,
        hint: Option<u64>,
    },
    Held {
        hint: Option<u64>,
    },
    Accept,
    BeginBatch,
    OriginMoves {
        back: u64,
    },
}

fn arb_hint() -> impl Strategy<Value = Option<u64>> {
    prop_oneof![
        3 => prop::option::of(0u64..=300_000_000),
        1 => any::<u64>().prop_map(Some),
    ]
}

fn arb_op() -> impl Strategy<Value = PaceOp> {
    prop_oneof![
        4 => (0u64..=2, 0usize..=32, arb_hint()).prop_map(|(behind, in_flight, hint)| {
            PaceOp::Refuse { behind, in_flight, hint }
        }),
        1 => arb_hint().prop_map(|hint| PaceOp::Held { hint }),
        4 => Just(PaceOp::Accept),
        1 => Just(PaceOp::BeginBatch),
        1 => (0u64..=5_000_000).prop_map(|back| PaceOp::OriginMoves { back }),
    ]
}

fn arb_config() -> impl Strategy<Value = LaneConfig> {
    (0usize..=16, 0u64..=100_000_000).prop_map(|(ceiling, base_us)| LaneConfig {
        ceiling,
        ..LaneConfig::microseconds(1, base_us)
    })
}

/// The lane after `op`, held to the operation's specification.
fn step(
    cfg: &LaneConfig,
    before: LaneState,
    op: PaceOp,
    now: u64,
    jitter: u64,
) -> Result<LaneState, TestCaseError> {
    let mut lane = before;
    let holds = match op {
        PaceOp::Refuse {
            behind,
            in_flight,
            hint,
        } => {
            let refused = spec::Refused {
                epoch: before.epoch.saturating_sub(behind),
                in_flight,
                hint,
                now,
            };
            let outcome = lane.on_refusal(cfg, refused.epoch, in_flight, hint, now, |_| jitter);
            spec::refusal_is_exact(&before, cfg, refused, &lane, outcome)
        }
        PaceOp::Held { hint } => {
            let said = lane.on_held(cfg, hint, now, |_| jitter);
            spec::held_is_exact(&before, cfg, hint, now, &lane, said)
        }
        PaceOp::Accept => {
            let widened = lane.on_accept(cfg);
            spec::accept_is_exact(&before, cfg, &lane, widened)
        }
        PaceOp::BeginBatch => {
            lane.uncount();
            spec::uncount_is_exact(&before, &lane)
        }
        PaceOp::OriginMoves { back } => {
            lane.shift_origin(back);
            spec::shift_is_exact(&before, back, &lane)
        }
    };
    prop_assert!(holds, "{op:?} at {now}: {before:?} -> {lane:?}");
    prop_assert!(spec::width_in_bounds(&lane, cfg), "{lane:?}");
    Ok(lane)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn every_step_of_a_lane_is_the_one_its_specification_names(
        cfg in arb_config(),
        width in 0usize..=24,
        // A lane well on its way to giving up: from nothing counted, few sequences come that far.
        at_one in 0u32..GIVE_UP_REFUSALS,
        waited_at_one in prop_oneof![Just(0), GIVE_UP_WAIT_MS * 1_000 - 2..=GIVE_UP_WAIT_MS * 1_000],
        ops in prop::collection::vec((arb_op(), 0u64..=200_000_000, any::<u64>()), 1..=64),
    ) {
        let mut lane = LaneState::new(width, cfg.ceiling);
        prop_assert!(spec::new_is_exact(width, &cfg, &lane));
        lane.at_one = at_one;
        lane.waited_at_one = waited_at_one;
        let mut now = 0u64;
        for (op, passed, jitter) in ops {
            now = now.saturating_add(passed);
            lane = step(&cfg, lane, op, now, jitter)?;
        }
    }

    #[test]
    fn the_production_config_is_the_one_written_out(ceiling in 0usize..=4, base_us in any::<u64>()) {
        prop_assert_eq!(
            LaneConfig::microseconds(ceiling, base_us),
            spec::production_config(ceiling, base_us)
        );
    }

    #[test]
    fn a_wait_reaches_both_its_bounds_and_passes_neither(
        cfg in arb_config(),
        refusals in 0u32..=64,
        hint in any::<u64>(),
        jitter in any::<u64>(),
    ) {
        let backoff = |draw: u64| {
            backoff_ms(refusals, cfg.base_wait, cfg.backoff_cap, cfg.cap_in_bases, |_| draw)
        };
        let bounds = spec::backoff_bounds(&cfg, refusals);
        prop_assert_eq!(backoff(0), bounds.least);
        prop_assert_eq!(backoff(u64::MAX), bounds.most);
        prop_assert!((bounds.least..=bounds.most).contains(&backoff(jitter)));

        let hinted = |draw: u64| clamp_hint_ms(hint, cfg.hint_cap, |_| draw);
        let bounds = spec::hint_bounds(&cfg, hint);
        prop_assert_eq!(hinted(0), bounds.least);
        prop_assert_eq!(hinted(u64::MAX), bounds.most);
        prop_assert!((bounds.least..=bounds.most).contains(&hinted(jitter)));
    }

    #[test]
    fn a_hold_and_its_count_are_the_ones_their_specifications_name(
        resume_at in prop::option::of(0u64..=20_000),
        counted_until in prop::option::of(0u64..=20_000),
        waited_at_one in 0u64..=20_000,
        now in 0u64..=20_000,
        until in 0u64..=20_000,
    ) {
        let before = LaneState { waited_at_one, counted_until, resume_at, ..LaneState::new(1, 4) };
        let mut held = before;
        let said = held.hold(until);
        prop_assert!(spec::hold_is_exact(&before, until, &held, said));
        let mut counted = before;
        counted.count_held(now, until);
        prop_assert!(spec::count_is_exact(&before, now, until, &counted));
    }
}
