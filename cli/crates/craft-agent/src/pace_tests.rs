use super::*;

fn none(_: u64) -> u64 {
    0
}

fn all(n: u64) -> u64 {
    n
}

fn pace(ceiling: usize) -> Pace {
    Pace::new(NonZeroUsize::new(ceiling).unwrap()).jittered(none)
}

fn rate(hint: Option<u64>) -> Refusal {
    Refusal {
        said: "429 Too Many Requests".into(),
        hint: hint.map(Duration::from_secs),
    }
}

const M: &str = "glm";

#[test]
fn a_lane_starts_at_the_ceiling_and_a_resumed_one_at_its_saved_width_held_to_it() {
    let p = pace(8);
    assert_eq!(p.width(M), 8);
    assert!(p.widths().is_empty());
    let p = Pace::resumed(
        NonZeroUsize::new(4).unwrap(),
        [(M.to_owned(), 3), ("big".to_owned(), 9), (String::new(), 0)],
    );
    assert_eq!((p.width(M), p.width("big"), p.width("")), (3, 4, 1));
    assert_eq!(p.width("other"), 4);
    assert_eq!(p.ceiling().get(), 4);
}

#[test]
fn a_refusal_halves_the_runs_in_flight_and_holds_the_lane_for_the_backoff() {
    let mut p = pace(8);
    let now = Instant::now();
    let slowed = p.refused(M, 0, 5, &rate(None), now);
    assert_eq!(
        slowed,
        Paced::Slowed {
            from: 8,
            to: 2,
            wait: BACKOFF_BASE / 2
        }
    );
    assert_eq!(p.width(M), 2);
    assert_eq!(p.widths(), BTreeMap::from([(M.to_owned(), 2)]));
    assert_eq!(p.held_until(M, now), Some(now + BACKOFF_BASE / 2));
    assert_eq!(p.held_until(M, now + BACKOFF_BASE), None);
    assert_eq!(p.width("other"), 8, "another model's lane is its own");
    assert_eq!(p.epoch(M), 1);
}

#[test]
fn a_refusal_of_a_run_started_before_the_slowing_slows_nothing() {
    let mut p = pace(8);
    let now = Instant::now();
    assert!(matches!(
        p.refused(M, 0, 8, &rate(None), now),
        Paced::Slowed { to: 4, .. }
    ));
    assert_eq!(p.refused(M, 0, 7, &rate(None), now), Paced::Again);
    assert_eq!(p.width(M), 4);
    assert!(matches!(
        p.refused(M, 1, 4, &rate(None), now),
        Paced::Slowed { from: 4, to: 2, .. }
    ));
}

#[test]
fn the_backoff_doubles_to_its_cap_and_its_jitter_stays_within_it() {
    let mut low = pace(1);
    let mut high = Pace::new(NonZeroUsize::MIN).jittered(all);
    let now = Instant::now();
    let mut waits = Vec::new();
    for _ in 0..7 {
        let (Paced::Slowed { wait: a, .. }, Paced::Slowed { wait: b, .. }) = (
            low.refused(M, low.epoch(M), 1, &rate(None), now),
            high.refused(M, high.epoch(M), 1, &rate(None), now),
        ) else {
            panic!("gave up early");
        };
        waits.push((a.as_secs(), b.as_secs()));
    }
    assert_eq!(
        waits,
        [
            (1, 2),
            (2, 4),
            (4, 8),
            (8, 16),
            (16, 32),
            (30, 60),
            (30, 60)
        ]
    );
}

#[test]
fn the_providers_hint_is_waited_for_up_to_its_cap() {
    let mut p = pace(4);
    let now = Instant::now();
    assert!(matches!(
        p.refused(M, 0, 4, &rate(Some(7)), now),
        Paced::Slowed { wait, .. } if wait == Duration::from_secs(7)
    ));
    assert!(matches!(
        p.refused(M, 1, 2, &rate(Some(3600)), now),
        Paced::Slowed { wait, .. } if wait == HINT_CAP
    ));
    let mut j = Pace::new(NonZeroUsize::MIN).jittered(all);
    assert!(matches!(
        j.refused(M, 0, 1, &rate(Some(8)), now),
        Paced::Slowed { wait, .. } if wait == Duration::from_secs(10)
    ));
    // A hint shorter than the backoff waits the backoff: the second refusal's, two seconds
    // doubled and jittered up to the whole.
    // (After the first refusal's hold has run out, so the hold in force is this one's.)
    let later = now + Duration::from_secs(60);
    assert!(matches!(
        j.refused(M, 1, 1, &rate(Some(0)), later),
        Paced::Slowed { wait, .. } if wait == BACKOFF_BASE * 2
    ));
}

/// The longest a provider's hint holds a lane: its cap and a quarter of the cap, the jitter taken
/// from the cut hint, not the one asked.
#[test]
fn a_hint_past_its_cap_is_jittered_from_the_cap() {
    let mut p = Pace::new(NonZeroUsize::MIN).jittered(all);
    assert!(matches!(
        p.refused(M, 0, 1, &rate(Some(3600)), Instant::now()),
        Paced::Slowed { wait, .. } if wait == HINT_CAP + HINT_CAP / 4
    ));
}

#[test]
fn a_run_of_accepted_requests_widens_by_one_up_to_the_ceiling() {
    let mut p = pace(4);
    let now = Instant::now();
    p.refused(M, 0, 4, &rate(None), now);
    p.refused(M, 1, 2, &rate(None), now);
    assert_eq!(p.width(M), 1);
    // The width last refused at (two) is stepped up to over four windows; past it, one each.
    assert_eq!(p.accepted(M), None);
    let mut widened = Vec::new();
    for _ in 0..40 {
        if let Some(w) = p.accepted(M) {
            widened.push(w);
        }
    }
    assert_eq!(widened, [(1, 2), (2, 3), (3, 4)]);
    assert_eq!(p.width(M), 4);
    assert_eq!(p.accepted(M), None, "never above the ceiling");
}

#[test]
fn a_lane_at_its_ceiling_is_not_widened() {
    let mut p = pace(2);
    for _ in 0..10 {
        assert_eq!(p.accepted(M), None);
    }
    assert_eq!(p.width(M), 2);
}

#[test]
fn widening_takes_a_window_as_wide_as_the_lane() {
    let mut p = pace(8);
    let now = Instant::now();
    p.refused(M, 0, 8, &rate(None), now);
    assert_eq!(p.width(M), 4);
    p.refused(M, 1, 8, &rate(None), now);
    assert_eq!(p.width(M), 2);
    // Refused at eight in flight: three and four are below it, one window each.
    let mut n = 0;
    while p.accepted(M).is_none() {
        n += 1;
    }
    assert_eq!((n + 1, p.width(M)), (2, 3));
    let mut n = 0;
    while p.accepted(M).is_none() {
        n += 1;
    }
    assert_eq!((n + 1, p.width(M)), (3, 4));
}

#[test]
fn refusals_at_one_give_up_after_their_count() {
    let mut p = pace(1);
    let now = Instant::now();
    for i in 1..GIVE_UP_REFUSALS {
        assert!(
            matches!(
                p.refused(M, p.epoch(M), 1, &rate(Some(0)), now),
                Paced::Slowed { from: 1, to: 1, .. }
            ),
            "refusal {i}"
        );
    }
    assert_eq!(
        p.refused(M, p.epoch(M), 1, &rate(Some(0)), now),
        Paced::GaveUp
    );
}

#[test]
fn an_accepted_request_between_refusals_at_one_starts_the_count_again() {
    let mut p = pace(1);
    let now = Instant::now();
    for _ in 0..20 {
        for _ in 1..GIVE_UP_REFUSALS {
            assert!(matches!(
                p.refused(M, p.epoch(M), 1, &rate(Some(0)), now),
                Paced::Slowed { .. }
            ));
        }
        p.accepted(M);
    }
}

#[test]
fn refusals_at_one_give_up_once_their_wait_runs_past_the_budget() {
    let mut p = pace(1);
    let now = Instant::now();
    let per = HINT_CAP;
    let before = u32::try_from(GIVE_UP_WAIT.as_secs() / per.as_secs()).unwrap();
    assert!(before + 1 < GIVE_UP_REFUSALS, "the wait budget comes first");
    // Each of these holds is slept, the next refusal coming as it ends; the refusal after the
    // last of them gives up.
    let mut at = now;
    for _ in 0..before {
        assert!(matches!(
            p.refused(M, p.epoch(M), 1, &rate(Some(3600)), at),
            Paced::Slowed { .. }
        ));
        at += per;
    }
    assert_eq!(
        p.refused(M, p.epoch(M), 1, &rate(Some(3600)), at),
        Paced::GaveUp
    );
}

#[test]
fn refusals_above_one_never_give_up() {
    let mut p = pace(16);
    let now = Instant::now();
    for _ in 0..3 {
        assert!(matches!(
            p.refused(M, p.epoch(M), 16, &rate(Some(0)), now),
            Paced::Slowed { .. }
        ));
    }
    assert_eq!(p.width(M), 2);
}

#[test]
fn the_random_jitter_stays_within_its_bound() {
    assert_eq!(random_to(0), 0);
    for _ in 0..200 {
        assert!(random_to(3) <= 3);
    }
    let draws: std::collections::HashSet<u64> = (0..200).map(|_| random_to(1000)).collect();
    assert!(draws.len() > 1, "{draws:?}");
}

#[test]
fn stepping_up_to_the_width_last_refused_at_takes_four_windows() {
    let mut p = pace(4);
    p.refused(M, 0, 2, &rate(None), Instant::now());
    assert_eq!(p.width(M), 1);
    let mut n = 1;
    while p.accepted(M).is_none() {
        n += 1;
    }
    assert_eq!((n, p.width(M)), (PROBE_WINDOWS, 2));
}

#[test]
fn a_short_hint_never_cuts_the_backoff_so_giving_up_takes_the_backoff_s_time() {
    let mut p = pace(1);
    let now = Instant::now();
    let tiny = Refusal {
        said: "try again in 20ms".into(),
        hint: Some(Duration::from_millis(20)),
    };
    let mut waited = Duration::ZERO;
    let mut refusals = 0;
    loop {
        refusals += 1;
        match p.refused(M, p.epoch(M), 1, &tiny, now) {
            Paced::Slowed { wait, .. } => waited += wait,
            Paced::GaveUp => break,
            Paced::Again => panic!("a refusal of the current epoch"),
        }
    }
    assert_eq!(refusals, GIVE_UP_REFUSALS);
    // The backoff's halves, unjittered: 1 + 2 + 4 + 8 + 16 + 30 + 30 seconds.
    assert_eq!(waited, Duration::from_secs(91));
}

#[test]
fn an_accepted_request_ends_the_wait_counted_toward_giving_up() {
    let mut p = pace(1);
    let now = Instant::now();
    let per = u32::try_from(GIVE_UP_WAIT.as_secs() / HINT_CAP.as_secs()).unwrap();
    // Each round of refusals waits just short of the budget; without the reset the second round
    // would start past it and give up at once.
    let mut at = now;
    for _ in 0..2 {
        for _ in 0..per {
            assert!(matches!(
                p.refused(M, p.epoch(M), 1, &rate(Some(3600)), at),
                Paced::Slowed { .. }
            ));
            at += HINT_CAP;
        }
        p.accepted(M);
    }
}

#[test]
fn a_refusal_past_free_asks_holds_the_lane_and_counts_nothing_toward_giving_up() {
    let mut p = pace(1);
    let now = Instant::now();
    // Held, long and often first: each past-free refusal holds the lane, nothing counted — had
    // these counted, their number or their waits would give up at the next refusal at once.
    for _ in 0..20 {
        let wait = p.held(M, &rate(Some(3600)), now);
        assert_eq!(wait, HINT_CAP);
        assert_eq!(p.held_until(M, now), Some(now + HINT_CAP));
    }
    let at_one = |p: &mut Pace| p.refused(M, p.epoch(M), 1, &rate(Some(0)), now);
    for _ in 1..GIVE_UP_REFUSALS {
        assert!(matches!(at_one(&mut p), Paced::Slowed { .. }));
    }
    assert_eq!(at_one(&mut p), Paced::GaveUp, "the eighth counted refusal");
}

#[test]
fn a_new_batch_counts_toward_giving_up_afresh_and_keeps_the_lane() {
    let mut p = pace(4);
    let now = Instant::now();
    p.refused(M, 0, 2, &rate(None), now);
    assert_eq!(p.width(M), 1);
    for _ in 1..GIVE_UP_REFUSALS {
        assert!(matches!(
            p.refused(M, p.epoch(M), 1, &rate(Some(0)), now),
            Paced::Slowed { .. }
        ));
    }
    let held = p.held_until(M, now);
    p.begin_batch();
    assert_eq!((p.width(M), p.held_until(M, now)), (1, held));
    for _ in 1..GIVE_UP_REFUSALS {
        assert!(matches!(
            p.refused(M, p.epoch(M), 1, &rate(Some(0)), now),
            Paced::Slowed { .. }
        ));
    }
    // The wait at one starts afresh too.
    let mut p = pace(1);
    let per = u32::try_from(GIVE_UP_WAIT.as_secs() / HINT_CAP.as_secs()).unwrap();
    let mut at = now;
    for _ in 0..per {
        p.refused(M, p.epoch(M), 1, &rate(Some(3600)), at);
        at += HINT_CAP;
    }
    p.begin_batch();
    assert!(matches!(
        p.refused(M, p.epoch(M), 1, &rate(Some(3600)), at),
        Paced::Slowed { .. }
    ));
}

#[test]
fn a_backoff_from_another_first_wait_stops_as_many_first_waits_up() {
    assert_eq!(BACKOFF_BASE * CAP_IN_BASES, BACKOFF_CAP);
    let base = Duration::from_millis(10);
    let mut p = pace(1).jittered(all).backing_off(base);
    let now = Instant::now();
    let mut longest = Duration::ZERO;
    for _ in 0..GIVE_UP_REFUSALS - 1 {
        if let Paced::Slowed { wait, .. } = p.refused(M, p.epoch(M), 1, &rate(None), now) {
            longest = longest.max(wait);
        }
    }
    for _ in 0..20 {
        longest = longest.max(p.held(M, &rate(None), now));
    }
    assert_eq!(longest, base * CAP_IN_BASES);
}

#[test]
fn a_refusal_of_a_run_started_before_the_slowing_holds_the_lane_too() {
    let mut p = pace(16);
    let now = Instant::now();
    // Slowed three times: the lane's backoff is at its third level now, four seconds unjittered
    // (eight's half), past the first level's one.
    for in_flight in [16, 8, 4] {
        p.refused(M, p.epoch(M), in_flight, &rate(None), now);
    }
    assert_eq!(p.width(M), 2);
    // The slowings' holds have run out when a run started before them is refused: held again for
    // the current level, not the first.
    let later = now + Duration::from_secs(60);
    assert_eq!(p.held_until(M, later), None);
    assert_eq!(p.refused(M, 0, 7, &rate(None), later), Paced::Again);
    assert_eq!(p.held_until(M, later), Some(later + BACKOFF_BASE * 2));
    // Jittered as every backoff is: never below that level's half.
    let mut j = Pace::new(NonZeroUsize::new(16).unwrap()).jittered(all);
    for in_flight in [16, 8, 4] {
        j.refused(M, j.epoch(M), in_flight, &rate(None), now);
    }
    j.refused(M, 0, 7, &rate(None), later);
    assert_eq!(j.held_until(M, later), Some(later + BACKOFF_BASE * 4));
    // A provider's hint longer than the backoff is honoured.
    let much_later = later + Duration::from_secs(60);
    assert_eq!(
        p.refused(M, 0, 7, &rate(Some(30)), much_later),
        Paced::Again
    );
    assert_eq!(
        p.held_until(M, much_later),
        Some(much_later + Duration::from_secs(30))
    );
    // Nothing counted, the width as the slowings left it.
    assert_eq!(p.width(M), 2);
}

#[test]
fn the_time_held_counts_toward_giving_up_each_stretch_once() {
    let mut p = pace(1);
    let now = Instant::now();
    let per = u32::try_from(GIVE_UP_WAIT.as_secs() / HINT_CAP.as_secs()).unwrap();
    let mut at = now;
    // Each counted refusal comes under a long hold another refusal set — one past free asks, which
    // itself counts nothing — and asks a second itself: the hold in force, the two minutes, is what
    // it waits and what it counts, so the bound is reached on the time actually held.
    for _ in 0..per {
        p.held(M, &rate(Some(3600)), at);
        let slowed = p.refused(M, p.epoch(M), 1, &rate(Some(0)), at);
        assert_eq!(
            slowed,
            Paced::Slowed {
                from: 1,
                to: 1,
                wait: HINT_CAP
            }
        );
        // A second counted refusal within the same hold, the first time round, adds nothing: were
        // the stretch counted twice, the bound would come a hold early.
        if at == now {
            let again = p.refused(M, p.epoch(M), 1, &rate(Some(0)), at);
            assert!(matches!(again, Paced::Slowed { .. }));
        }
        at += HINT_CAP;
    }
    assert_eq!(
        p.refused(M, p.epoch(M), 1, &rate(Some(0)), at),
        Paced::GaveUp
    );
}

#[test]
fn no_refusal_shortens_a_hold_another_set() {
    let mut p = pace(8);
    let now = Instant::now();
    p.refused(M, 0, 8, &rate(Some(120)), now);
    let long = Some(now + HINT_CAP);
    let soon = now + Duration::from_secs(1);
    // A later slowing, an earlier slowing's own refusal and one past free asks, each short.
    p.refused(M, p.epoch(M), 4, &rate(Some(0)), soon);
    assert_eq!(p.held_until(M, soon), long);
    p.refused(M, 0, 4, &rate(Some(0)), soon);
    assert_eq!(p.held_until(M, soon), long);
    p.held(M, &rate(Some(0)), soon);
    assert_eq!(p.held_until(M, soon), long);
}

#[test]
fn a_refusal_past_free_asks_reports_the_hold_in_force() {
    let mut p = pace(1);
    let now = Instant::now();
    // With no hold before it: its own backoff, the first level's half unjittered.
    assert_eq!(p.held(M, &rate(Some(0)), now), BACKOFF_BASE / 2);
    // Under a provider's two-minute hold: that hold, not its own shorter backoff.
    let mut q = pace(1);
    q.refused(M, 0, 1, &rate(Some(3600)), now);
    assert_eq!(q.held(M, &rate(Some(0)), now), HINT_CAP);
}

#[test]
fn an_instant_before_the_first_one_seen_moves_no_hold_and_counts_no_stretch_twice() {
    let mut p = pace(1);
    let later = Instant::now() + Duration::from_secs(600);
    p.refused(M, 0, 1, &rate(Some(120)), later);
    let held = Some(later + HINT_CAP);
    assert_eq!(p.held_until(M, later), held);
    // Another model's refusal, stamped five minutes earlier: every lane keeps its instants.
    let earlier = later.checked_sub(Duration::from_secs(300)).unwrap();
    p.held("other", &rate(Some(0)), earlier);
    assert_eq!(p.held_until(M, later), held);
    assert_eq!(
        p.held_until("other", earlier),
        Some(earlier + BACKOFF_BASE / 2)
    );
    // The two minutes counted already are counted still: within them a refusal adds nothing.
    let before = p.lanes[M].waited_at_one;
    p.refused(M, p.epoch(M), 1, &rate(Some(0)), later);
    assert_eq!(p.lanes[M].waited_at_one, before);
    assert_eq!(Duration::from_micros(before), HINT_CAP);
}

#[test]
fn a_wait_s_jitter_is_drawn_from_its_span_in_milliseconds() {
    let mut p = pace(8).jittered(|span_ms| span_ms / 2);
    let now = Instant::now();
    // The first backoff's span is its upper half, a second: half of it drawn, neither end reached.
    assert_eq!(p.held(M, &rate(None), now), BACKOFF_BASE * 3 / 4);
    // A hint's span is its quarter.
    let mut q = pace(8).jittered(|span_ms| span_ms / 2);
    assert_eq!(
        q.held(M, &rate(Some(40)), now),
        Duration::from_secs(40 + 10 / 2)
    );
}
