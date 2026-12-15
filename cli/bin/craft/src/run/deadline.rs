//! A task's deadline by its kind, the one the binary plans the Claude Code driver's by
//! (`craft_step::claude::plan::deadline_ms`) and every task's prompt names (`craft_step::limit`):
//! the scout's 15 minutes, a lens's 90 — a single lens legitimately ran 46 —, an audit dimension's
//! 90 as it reads the whole scope, and 30 for the rest. A task past it is abandoned.

use std::time::Duration;

/// The deadline of a task of `kind`; the default for a kind not named.
pub(crate) fn deadline_of(kind: Option<&str>) -> Duration {
    Duration::from_millis(craft_step::claude::plan::deadline_ms(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_phase_deadline() {
        assert_eq!(deadline_of(Some("scout")), Duration::from_mins(15));
        assert_eq!(deadline_of(Some("seam")), Duration::from_mins(90));
        assert_eq!(deadline_of(Some("dimension")), Duration::from_mins(90));
        assert_eq!(deadline_of(Some("verify")), Duration::from_mins(30));
        assert_eq!(deadline_of(None), Duration::from_mins(30));
    }
}
