#![no_main]

use craft_kernel::pace::{LaneConfig, LaneState, PaceOutcome};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let ceiling = usize::from(first % 16) + 1;
    let cfg = LaneConfig::milliseconds(ceiling);
    let mut lane = LaneState::new(ceiling, ceiling);
    let mut now: u64 = 0;

    for chunk in rest.chunks_exact(4) {
        let tag = chunk[0] & 3;
        let in_flight = usize::from(chunk[1] % 32);
        let hint = if chunk[0] & 4 != 0 {
            Some(u64::from(chunk[2]).saturating_mul(1_000))
        } else {
            None
        };
        let dt = u64::from(chunk[3]).saturating_mul(500);
        let jitter_pct = u64::from((chunk[0] >> 3) & 15) * 100 / 15;
        let before = lane;
        now = now.saturating_add(dt);

        match tag {
            0 => {
                let stale = chunk[0] & 128 != 0;
                let epoch = if stale && before.epoch > 0 {
                    before.epoch - 1
                } else {
                    before.epoch
                };
                let out = lane.on_refusal(&cfg, epoch, in_flight, hint, now, |span| {
                    span.saturating_mul(jitter_pct) / 100
                });
                if epoch < before.epoch {
                    assert_eq!(out, PaceOutcome::Again);
                    assert_eq!(lane.at_one, before.at_one);
                    assert_eq!(lane.waited_at_one, before.waited_at_one);
                    assert_eq!(lane.width, before.width);
                    assert_eq!(lane.epoch, before.epoch);
                } else if before.width == 1
                    && (before.at_one.saturating_add(1) >= cfg.give_up_refusals
                        || before.waited_at_one >= cfg.give_up_wait)
                {
                    assert_eq!(out, PaceOutcome::GaveUp);
                }
                if let Some(old_c) = before.counted_until {
                    assert!(lane.counted_until >= Some(old_c));
                }
            }
            1 => {
                let _ = lane.on_held(&cfg, hint, now, |span| {
                    span.saturating_mul(jitter_pct) / 100
                });
                assert_eq!(lane.width, before.width);
                assert_eq!(lane.at_one, before.at_one);
                assert_eq!(lane.waited_at_one, before.waited_at_one);
            }
            2 => {
                let _ = lane.on_accept(&cfg);
                assert_eq!(lane.at_one, 0);
                assert_eq!(lane.waited_at_one, 0);
                assert_eq!(lane.counted_until, None);
            }
            _ => {
                lane.uncount();
                assert_eq!(lane.width, before.width);
                assert_eq!(lane.resume_at, before.resume_at);
            }
        }

        assert!(lane.width >= 1 && lane.width <= cfg.effective_ceiling());
        if let Some(old_resume) = before.resume_at {
            assert!(lane.resume_at >= Some(old_resume));
        }
    }
});
