#![no_main]

//! Any sequence of a lane's steps, each held to the specification the Kani proofs hold it to.

use craft_kernel::pace::{LaneConfig, LaneState};
use craft_proofs::specs::pace as spec;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, Arbitrary)]
enum Op {
    Refuse {
        behind: u8,
        in_flight: u8,
        hint: Option<u64>,
        /// What the jitter answers by turn, in parts of its span (`spec::jitter_of`).
        jitter: [u8; 2],
    },
    Held {
        hint: Option<u32>,
        jitter: [u8; 2],
    },
    Accept,
    BeginBatch,
    OriginMoves {
        back: u32,
    },
}

fn step(cfg: &LaneConfig, before: LaneState, op: &Op, now: u64) -> LaneState {
    let mut lane = before;
    let holds = match *op {
        Op::Refuse {
            behind,
            in_flight,
            hint,
            jitter,
        } => {
            let refused = spec::Refused {
                epoch: before.epoch.saturating_sub(u64::from(behind % 3)),
                in_flight: usize::from(in_flight),
                hint,
                now,
            };
            let (epoch, in_flight) = (refused.epoch, refused.in_flight);
            let outcome =
                lane.on_refusal(cfg, epoch, in_flight, hint, now, spec::jitter_of(jitter));
            spec::refusal_is_exact(
                &before,
                cfg,
                refused,
                &lane,
                outcome,
                spec::jitter_of(jitter),
            )
        }
        Op::Held { hint, jitter } => {
            let hint = hint.map(u64::from);
            let said = lane.on_held(cfg, hint, now, spec::jitter_of(jitter));
            spec::held_is_exact(
                &before,
                cfg,
                hint,
                now,
                &lane,
                said,
                spec::jitter_of(jitter),
            )
        }
        Op::Accept => {
            let widened = lane.on_accept(cfg);
            spec::accept_is_exact(&before, cfg, &lane, widened)
        }
        Op::BeginBatch => {
            lane.uncount();
            spec::uncount_is_exact(&before, &lane)
        }
        Op::OriginMoves { back } => {
            lane.shift_origin(u64::from(back));
            spec::shift_is_exact(&before, u64::from(back), &lane)
        }
    };
    assert!(holds, "{op:?} at {now}: {before:?} -> {lane:?}");
    assert!(spec::width_in_bounds(&lane, cfg), "{lane:?}");
    lane
}

fuzz_target!(|input: (u8, u8, u32, u8, u32, Vec<(Op, u32)>)| {
    let (ceiling, width, base_us, at_one, waited_at_one, ops) = input;
    let cfg = LaneConfig {
        ceiling: usize::from(ceiling % 17),
        ..LaneConfig::microseconds(1, u64::from(base_us))
    };
    let mut lane = LaneState::new(usize::from(width), cfg.ceiling);
    assert!(spec::new_is_exact(usize::from(width), &cfg, &lane));
    // Counts already begun: a sequence from none seldom reaches the give-up bound.
    lane.at_one = u32::from(at_one % 8);
    lane.waited_at_one = u64::from(waited_at_one);
    let mut now = 0u64;
    for (op, passed) in &ops {
        now = now.saturating_add(u64::from(*passed));
        lane = step(&cfg, lane, op, now);
    }
});
