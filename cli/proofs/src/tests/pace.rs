use craft_kernel::pace::{
    GIVE_UP_REFUSALS, GIVE_UP_WAIT_MS, LaneConfig, LaneState, PROBE_WINDOWS, backoff_ms,
    clamp_hint_ms, wait_ms,
};

use crate::specs::pace as spec;

const TICKS: [u64; 5] = [0, 1_000, 2_000_000, 700_000_000, u64::MAX];
/// None of its span, the most there is, and parts of it that differ by turn, over the whole too.
const JITTERS: [[u8; 2]; 4] = [[0, 0], [255, 255], [90, 30], [20, 240]];
const HINTS: [Option<u64>; 4] = [None, Some(0), Some(5_000_000), Some(u64::MAX)];

fn configs() -> impl Iterator<Item = LaneConfig> {
    [0, 1, 2, 5, 8]
        .into_iter()
        .flat_map(|ceiling| [1_000, 2_000_000, u64::MAX].map(|base| (ceiling, base)))
        .map(|(ceiling, base)| LaneConfig {
            ceiling,
            ..LaneConfig::microseconds(1, base)
        })
}

/// Lanes at the edges of each count, held and not.
fn lanes() -> Vec<LaneState> {
    let mut all = Vec::new();
    for width in [0usize, 1, 2, 7, 9] {
        for (refusals, at_one) in [
            (0, 0),
            (3, GIVE_UP_REFUSALS - 2),
            (40, GIVE_UP_REFUSALS - 1),
        ] {
            for waited_at_one in [0, GIVE_UP_WAIT_MS * 1_000 - 1, GIVE_UP_WAIT_MS * 1_000] {
                for resume_at in [None, Some(3_000_000), Some(900_000_000)] {
                    for streak in [0, width.saturating_sub(1), width * PROBE_WINDOWS] {
                        all.push(LaneState {
                            width,
                            epoch: 4,
                            streak,
                            refusals,
                            at_one,
                            waited_at_one,
                            counted_until: resume_at.map(|at| at / 2),
                            resume_at,
                            refused_at: (refusals > 0).then_some(width + 1),
                        });
                    }
                }
            }
        }
    }
    all
}

#[test]
fn the_production_config_is_the_one_written_out() {
    for ceiling in [0, 1, 2, 8, usize::MAX] {
        for base_us in TICKS {
            assert_eq!(
                LaneConfig::microseconds(ceiling, base_us),
                spec::production_config(ceiling, base_us)
            );
        }
    }
}

#[test]
fn every_wait_is_the_one_its_specification_names() {
    for cfg in configs() {
        for (refusals, parts) in [0, 1, 2, 3, 5, 6, 17, 18, u32::MAX]
            .into_iter()
            .flat_map(|r| JITTERS.map(|parts| (r, parts)))
        {
            let jitter = || spec::jitter_of(parts);
            let (base, cap, bases) = (cfg.base_wait, cfg.backoff_cap, cfg.cap_in_bases);
            assert_eq!(
                backoff_ms(refusals, base, cap, bases, jitter()),
                spec::backoff(&cfg, refusals, jitter()),
                "{cfg:?} refusals={refusals} jitter={parts:?}"
            );
            for hint in HINTS {
                assert_eq!(
                    wait_ms(&cfg, refusals, hint, jitter()),
                    spec::wait(&cfg, refusals, hint, jitter()),
                    "{cfg:?} refusals={refusals} {hint:?} jitter={parts:?}"
                );
            }
            for hint in [0, 3, 1_000_000, u64::MAX] {
                assert_eq!(
                    clamp_hint_ms(hint, cfg.hint_cap, jitter()),
                    spec::hinted(&cfg, hint, jitter()),
                    "hint={hint} jitter={parts:?}"
                );
            }
        }
    }
}

#[test]
fn every_refusal_does_what_its_specification_says() {
    for cfg in configs() {
        for before in lanes() {
            for (epoch, in_flight) in [(3, 4), (4, 0), (4, 1), (4, 5), (5, 9)] {
                for (hint, now, jitter) in HINTS
                    .into_iter()
                    .flat_map(|h| TICKS.map(|t| (h, t)))
                    .flat_map(|(h, t)| JITTERS.map(|j| (h, t, j)))
                {
                    let refused = spec::Refused {
                        epoch,
                        in_flight,
                        hint,
                        now,
                    };
                    let mut lane = before;
                    let out =
                        lane.on_refusal(&cfg, epoch, in_flight, hint, now, spec::jitter_of(jitter));
                    assert!(
                        spec::refusal_is_exact(
                            &before,
                            &cfg,
                            refused,
                            &lane,
                            out,
                            spec::jitter_of(jitter)
                        ),
                        "{cfg:?} {refused:?} jitter={jitter:?}: {before:?} -> {lane:?} {out:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn every_other_step_does_what_its_specification_says() {
    for cfg in configs() {
        for width in [0, 1, 4, 99] {
            let lane = LaneState::new(width, cfg.ceiling);
            assert!(spec::new_is_exact(width, &cfg, &lane), "{cfg:?} {lane:?}");
        }
        for before in lanes() {
            let mut lane = before;
            let widened = lane.on_accept(&cfg);
            assert!(
                spec::accept_is_exact(&before, &cfg, &lane, widened),
                "{cfg:?}: {before:?} -> {lane:?} {widened:?}"
            );
            assert!(spec::width_in_bounds(&lane, &cfg));
            for (hint, now, jitter) in HINTS
                .into_iter()
                .flat_map(|h| TICKS.map(|t| (h, t)))
                .flat_map(|(h, t)| JITTERS.map(|j| (h, t, j)))
            {
                let mut lane = before;
                let said = lane.on_held(&cfg, hint, now, spec::jitter_of(jitter));
                assert!(
                    spec::held_is_exact(
                        &before,
                        &cfg,
                        hint,
                        now,
                        &lane,
                        said,
                        spec::jitter_of(jitter)
                    ),
                    "{cfg:?} {hint:?} at {now} jitter={jitter:?}: {before:?} -> {lane:?} {said}"
                );
            }
        }
    }
}

#[test]
fn every_change_of_a_lanes_instants_does_what_its_specification_says() {
    for before in lanes() {
        let mut lane = before;
        lane.uncount();
        assert!(spec::uncount_is_exact(&before, &lane));
        for at in TICKS {
            let mut lane = before;
            let said = lane.hold(at);
            assert!(spec::hold_is_exact(&before, at, &lane, said));
            let mut lane = before;
            lane.shift_origin(at);
            assert!(spec::shift_is_exact(&before, at, &lane));
            for until in TICKS {
                let mut lane = before;
                lane.count_held(at, until);
                assert!(spec::count_is_exact(&before, at, until, &lane));
            }
        }
    }
}
