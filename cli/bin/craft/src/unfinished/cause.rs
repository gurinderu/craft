//! Why the Claude Code driver stopped a run (realm @nick/craft, node #638): a cause it names, or —
//! for a step it lost — one the binary chooses from what only the driver saw of that step
//! (#731): the harness refused its command, else the account's usage limit the driver saw, else
//! the step's own class, the run's start or a step of the binary.

use craft_review::filing::StopCause;

/// Why the driver stopped the run, as the run store counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Cause {
    Start,
    Limit,
    Harness,
    Host,
    Step,
    Rounds,
}

impl From<Cause> for StopCause {
    fn from(c: Cause) -> Self {
        match c {
            Cause::Start => Self::Start,
            Cause::Limit => Self::Limit,
            Cause::Harness => Self::Harness,
            Cause::Host => Self::Host,
            Cause::Step => Self::Step,
            Cause::Rounds => Self::Rounds,
        }
    }
}

/// Which step the driver lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Lost {
    /// The run's start or resume.
    Start,
    /// A step of the binary past the start.
    Step,
}

impl Lost {
    const fn otherwise(self) -> StopCause {
        match self {
            Self::Start => StopCause::Start,
            Self::Step => StopCause::Step,
        }
    }
}

/// The cause of a stop on the step `lost`: a harness refusal of its command stands, a seen usage
/// limit replaces any other loss (realm @nick/craft, node #731), else the step's own class.
pub(crate) fn cause_of(lost: Lost, harness: bool, limit: Option<&str>) -> StopCause {
    if harness {
        StopCause::Harness
    } else if limit.is_some_and(|l| !l.trim().is_empty()) {
        StopCause::Limit
    } else {
        lost.otherwise()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_refusal_wins_over_the_limit_which_wins_over_the_step() {
        for lost in [Lost::Start, Lost::Step] {
            assert_eq!(cause_of(lost, true, Some("weekly")), StopCause::Harness);
            assert_eq!(cause_of(lost, false, Some("weekly")), StopCause::Limit);
        }
        assert_eq!(cause_of(Lost::Start, false, None), StopCause::Start);
        assert_eq!(cause_of(Lost::Step, false, Some(" ")), StopCause::Step);
    }
}
