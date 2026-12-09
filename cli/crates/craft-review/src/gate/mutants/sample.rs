//! Which of a package's mutants are tested when they do not all fit the budget (realm @nick/craft,
//! node #902): the order they are taken in leaves no changed file out — one mutant of each file
//! first, then the rest in turn across the files —, and how many fit after the first ones is
//! counted from what those first ones cost. The first ones run with the package's baseline, which
//! cargo-mutants builds and tests first; what follows is only as many more as the budget holds.

use std::time::Duration;

use super::listed::Listed;

/// What a run beside the mutants costs beyond them: cargo-mutants' start, reading the workspace,
/// a dev shell entered again.
const OVERHEAD: Duration = Duration::from_secs(15);
/// The part of the time left that more mutants are planned into: the rest is room for an estimate
/// that came out low.
const PLANNED: f64 = 0.9;
/// cargo-mutants' own floor of a test's timeout, and how many baselines it allows a test.
const MIN_TIMEOUT_SECS: u64 = 20;
const TIMEOUT_TIMES: u64 = 5;

/// `listed` in the order they are taken: the first of each file, by the list's own order, then the
/// second of each, and so on.
pub(crate) fn in_turn<'a>(listed: &[&'a Listed]) -> Vec<&'a Listed> {
    let mut files: Vec<(&str, Vec<&'a Listed>)> = Vec::new();
    for m in listed {
        match files.iter_mut().find(|(f, _)| *f == m.file) {
            Some((_, of)) => of.push(m),
            None => files.push((m.file.as_str(), vec![m])),
        }
    }
    let deepest = files.iter().map(|(_, of)| of.len()).max().unwrap_or(0);
    (0..deepest)
        .flat_map(|i| files.iter().filter_map(move |(_, of)| of.get(i).copied()))
        .collect()
}

/// How many files `listed` holds: the first ones taken, one of each.
pub(crate) fn files(listed: &[&Listed]) -> usize {
    let mut seen: Vec<&str> = Vec::new();
    for m in listed {
        if !seen.contains(&m.file.as_str()) {
            seen.push(&m.file);
        }
    }
    seen.len()
}

/// What one mutant is estimated to cost: the mean of `measured`, the first ones' builds and tests,
/// in milliseconds; none when none was measured.
pub(crate) fn estimate(measured: &[u64]) -> Option<Duration> {
    let n = u64::try_from(measured.len()).ok().filter(|n| *n > 0)?;
    Some(
        Duration::from_millis(measured.iter().sum::<u64>().div_ceil(n))
            .max(Duration::from_millis(1)),
    )
}

/// How many more mutants at `each` fit in `share` of the time left.
pub(crate) fn fit(share: Duration, each: Duration) -> usize {
    let planned = share.mul_f64(PLANNED).saturating_sub(OVERHEAD);
    usize::try_from(planned.as_millis() / each.as_millis().max(1)).unwrap_or(usize::MAX)
}

/// The timeout of a test that follows a baseline whose tests took `baseline`: cargo-mutants' own
/// rule, which it applies only when it ran the baseline itself.
pub(crate) fn timeout(baseline: Duration) -> u64 {
    u64::try_from(baseline.as_millis().div_ceil(1000))
        .unwrap_or(u64::MAX)
        .saturating_mul(TIMEOUT_TIMES)
        .max(MIN_TIMEOUT_SECS)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::listed::Listed;
    use super::{estimate, files, fit, in_turn, timeout};

    fn m(file: &str, n: u32) -> Listed {
        Listed {
            name: format!("{file}:{n}"),
            package: "p".into(),
            file: file.into(),
        }
    }

    #[test]
    fn every_file_gives_one_before_any_gives_a_second() {
        let all = [
            m("a", 1),
            m("a", 2),
            m("a", 3),
            m("b", 1),
            m("c", 1),
            m("c", 2),
        ];
        let refs: Vec<&Listed> = all.iter().collect();
        let names: Vec<&str> = in_turn(&refs).iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["a:1", "b:1", "c:1", "a:2", "c:2", "a:3"]);
        assert_eq!(files(&refs), 3);
    }

    #[test]
    fn the_estimate_is_the_first_ones_mean_and_what_fits_leaves_room() {
        assert_eq!(estimate(&[]), None);
        assert_eq!(estimate(&[1000, 2001]), Some(Duration::from_millis(1501)));
        assert_eq!(estimate(&[0]), Some(Duration::from_millis(1)));
        // 100 s left: 90 planned, 15 of them the run's own start: 75 s of mutants at 10 s.
        assert_eq!(fit(Duration::from_secs(100), Duration::from_secs(10)), 7);
        assert_eq!(fit(Duration::from_secs(10), Duration::from_secs(1)), 0);
    }

    #[test]
    fn a_test_s_timeout_is_five_baselines_and_never_under_twenty_seconds() {
        assert_eq!(timeout(Duration::from_millis(1500)), 20);
        assert_eq!(timeout(Duration::from_millis(7200)), 40);
    }
}
