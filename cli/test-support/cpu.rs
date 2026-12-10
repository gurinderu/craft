//! How long a piece of work keeps the thread that runs it on a CPU, for a test that compares two
//! timings of one kind of work. On Linux it is the thread's own CPU clock, which the host's other
//! work does not advance: a test runner's other tests, or any load beside them, can stretch the
//! wall clock of one timing and not the other, and a ratio of wall-clock timings then says
//! nothing of the work. Elsewhere it is the wall clock.

use std::time::Duration;

/// `work`'s answer and the CPU time it took on this thread.
#[cfg(target_os = "linux")]
pub fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let started = on_cpu();
    let out = work();
    (out, on_cpu().saturating_sub(started))
}

/// `work`'s answer and the wall-clock time it took.
#[cfg(not(target_os = "linux"))]
pub fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let started = std::time::Instant::now();
    let out = work();
    (out, started.elapsed())
}

/// This thread's CPU time so far.
#[cfg(target_os = "linux")]
fn on_cpu() -> Duration {
    use nix::time::{ClockId, clock_gettime};
    clock_gettime(ClockId::CLOCK_THREAD_CPUTIME_ID)
        .expect("the thread's CPU clock reads on Linux")
        .into()
}
