//! One deadline for the whole check, under the hook's own 30 s limit (hooks.json): each gh or git
//! call it makes gets its own bound or what is left, whichever is shorter, and none starts once
//! nothing is left — the check then says it could not be made, before the harness kills it unsaid.

use std::time::{Duration, Instant};

/// The whole check's time, short of the harness's 30 s by what printing and logging take.
pub const TOTAL: Duration = Duration::from_secs(25);

/// When the check must have answered.
pub struct Deadline {
    end: Instant,
    total: Duration,
}

impl Deadline {
    /// The deadline `total` from now.
    pub fn after(total: Duration) -> Self {
        Self {
            end: Instant::now() + total,
            total,
        }
    }

    /// The bound of a call whose own is `own`: what is left when that is shorter; why not when
    /// nothing is.
    pub fn bound(&self, own: Duration) -> Result<Duration, String> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(format!(
                "the check ran out of its {} ms",
                self.total.as_millis()
            ));
        }
        Ok(own.min(left))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Deadline;

    #[test]
    fn a_call_gets_its_own_bound_or_what_is_left_and_none_past_the_end() {
        let wide = Deadline::after(Duration::from_secs(60));
        assert_eq!(
            wide.bound(Duration::from_secs(5)),
            Ok(Duration::from_secs(5))
        );
        let narrow = Deadline::after(Duration::from_secs(2));
        let left = narrow.bound(Duration::from_secs(10)).unwrap();
        assert!(
            left <= Duration::from_secs(2) && left > Duration::from_secs(1),
            "{left:?}"
        );
        let spent = Deadline::after(Duration::ZERO);
        assert_eq!(
            spent.bound(Duration::from_secs(5)),
            Err("the check ran out of its 0 ms".to_owned())
        );
    }
}
