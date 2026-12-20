use proptest::prelude::*;

use super::*;

#[derive(Debug, Clone)]
enum PaceOp {
    Refuse {
        stale: bool,
        in_flight: usize,
        hint: Option<u64>,
        dt_ms: u64,
        jitter_pct: u64,
    },
    Held {
        hint: Option<u64>,
        dt_ms: u64,
        jitter_pct: u64,
    },
    Accept {
        dt_ms: u64,
    },
    BeginBatch,
}

fn pace_op_strategy() -> impl Strategy<Value = PaceOp> {
    prop_oneof![
        (
            any::<bool>(),
            0usize..=32,
            prop::option::of(0u64..=300_000),
            0u64..=200_000,
            0u64..=100,
        )
            .prop_map(|(stale, in_flight, hint, dt_ms, jitter_pct)| {
                PaceOp::Refuse {
                    stale,
                    in_flight,
                    hint,
                    dt_ms,
                    jitter_pct,
                }
            }),
        (prop::option::of(0u64..=300_000), 0u64..=200_000, 0u64..=100).prop_map(
            |(hint, dt_ms, jitter_pct)| PaceOp::Held {
                hint,
                dt_ms,
                jitter_pct,
            }
        ),
        (0u64..=200_000).prop_map(|dt_ms| PaceOp::Accept { dt_ms }),
        Just(PaceOp::BeginBatch),
    ]
}

fn jitter_by_pct(pct: u64) -> impl FnMut(u64) -> u64 {
    move |span| span.saturating_mul(pct) / 100
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn random_pace_sequences_preserve_all_invariants(
        ceiling in 1usize..=16,
        initial_width in 0usize..=24,
        ops in prop::collection::vec(pace_op_strategy(), 1..=64),
    ) {
        let cfg = LaneConfig::milliseconds(ceiling);
        let mut lane = LaneState::new(initial_width, ceiling);
        let mut now: u64 = 0;

        prop_assert!(1 <= lane.width && lane.width <= cfg.effective_ceiling());

        for op in ops {
            let before = lane;
            match op {
                PaceOp::Refuse { stale, in_flight, hint, dt_ms, jitter_pct } => {
                    now = now.saturating_add(dt_ms);
                    let epoch = if stale && before.epoch > 0 {
                        before.epoch - 1
                    } else {
                        before.epoch
                    };
                    let outcome = lane.on_refusal(&cfg, epoch, in_flight, hint, now, jitter_by_pct(jitter_pct));

                    prop_assert!(1 <= lane.width && lane.width <= cfg.effective_ceiling());
                    if let Some(old_resume) = before.resume_at {
                        prop_assert!(lane.resume_at >= Some(old_resume));
                    }
                    if epoch < before.epoch {
                        prop_assert_eq!(outcome, PaceOutcome::Again);
                        prop_assert_eq!(lane.at_one, before.at_one);
                        prop_assert_eq!(lane.waited_at_one, before.waited_at_one);
                        prop_assert_eq!(lane.width, before.width);
                        prop_assert_eq!(lane.epoch, before.epoch);
                    } else if before.width == 1
                        && (before.at_one.saturating_add(1) >= cfg.give_up_refusals
                            || before.waited_at_one >= cfg.give_up_wait)
                    {
                        prop_assert_eq!(outcome, PaceOutcome::GaveUp);
                    }
                    if let Some(old_c) = before.counted_until {
                        prop_assert!(lane.counted_until >= Some(old_c));
                    }
                }
                PaceOp::Held { hint, dt_ms, jitter_pct } => {
                    now = now.saturating_add(dt_ms);
                    let _ = lane.on_held(&cfg, hint, now, jitter_by_pct(jitter_pct));
                    prop_assert!(1 <= lane.width && lane.width <= cfg.effective_ceiling());
                    prop_assert_eq!(lane.width, before.width);
                    prop_assert_eq!(lane.at_one, before.at_one);
                    prop_assert_eq!(lane.waited_at_one, before.waited_at_one);
                    if let Some(old_resume) = before.resume_at {
                        prop_assert!(lane.resume_at >= Some(old_resume));
                    }
                }
                PaceOp::Accept { dt_ms } => {
                    now = now.saturating_add(dt_ms);
                    let widened = lane.on_accept(&cfg);
                    prop_assert!(1 <= lane.width && lane.width <= cfg.effective_ceiling());
                    prop_assert_eq!(lane.at_one, 0);
                    prop_assert_eq!(lane.waited_at_one, 0);
                    prop_assert_eq!(lane.counted_until, None);
                    if let Some((from, to)) = widened {
                        prop_assert_eq!(to, from + 1);
                        prop_assert!(to <= cfg.effective_ceiling());
                    }
                }
                PaceOp::BeginBatch => {
                    lane.uncount();
                    prop_assert_eq!(lane.width, before.width);
                    prop_assert_eq!(lane.resume_at, before.resume_at);
                    prop_assert_eq!(lane.at_one, 0);
                    prop_assert_eq!(lane.waited_at_one, 0);
                    prop_assert_eq!(lane.counted_until, None);
                }
            }
        }
    }

    #[test]
    fn backoff_and_hint_respect_bounds(
        refusals in 0u32..=64,
        base_ms in 0u64..=100_000,
        hint_ms in 0u64..=1_000_000,
        jitter_pct in 0u64..=100,
    ) {
        let cap = base_ms.saturating_mul(u64::from(CAP_IN_BASES)).min(BACKOFF_CAP_MS);
        let b = backoff_ms(refusals, base_ms, BACKOFF_CAP_MS, CAP_IN_BASES, jitter_by_pct(jitter_pct));
        prop_assert!(b <= cap);
        let h = clamp_hint_ms(hint_ms, HINT_CAP_MS, jitter_by_pct(jitter_pct));
        prop_assert!(h <= HINT_CAP_MS + HINT_CAP_MS / 4);
    }

    #[test]
    fn count_held_never_double_counts(
        t0 in 0u64..=10_000,
        span1 in 0u64..=10_000,
        dt in 0u64..=10_000,
        span2 in 0u64..=10_000,
    ) {
        let mut lane = LaneState::new(1, 4);
        let u1 = t0.saturating_add(span1);
        lane.count_held(t0, u1);
        let after1 = lane.waited_at_one;
        prop_assert_eq!(after1, span1);

        let t1 = t0.saturating_add(dt);
        let u2 = t1.saturating_add(span2);
        lane.count_held(t1, u2);
        let expected_added = u2.saturating_sub(u1.max(t1));
        prop_assert_eq!(lane.waited_at_one, after1.saturating_add(expected_added));
        prop_assert!(lane.counted_until >= Some(u1));
    }
}
