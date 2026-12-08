//! Why the Claude Code driver stopped a run (realm @nick/craft, node #638): a cause it names, or —
//! for a step it lost — one the binary chooses from what only the driver saw of that step
//! (#731): the harness refused its command, else the account's usage limit the driver saw — or the
//! pace's give-up on the request rate, which names itself (#921) —, else the step's own class, the
//! run's start or a step of the binary.

use craft_review::filing::StopCause;

/// Why the driver stopped the run, as the run store counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Cause {
    Start,
    Limit,
    Rate,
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
            Cause::Rate => Self::Rate,
            Cause::Harness => Self::Harness,
            Cause::Host => Self::Host,
            Cause::Step => Self::Step,
            Cause::Rounds => Self::Rounds,
        }
    }
}

/// The cause by the name `--cause` gives it, as a recovery's stop mark keeps it
/// ([`craft_step::recovered`]).
pub(crate) const fn key(c: StopCause) -> &'static str {
    match c {
        StopCause::Start => "start",
        StopCause::Limit => "limit",
        StopCause::Rate => "rate",
        StopCause::Harness => "harness",
        StopCause::Host => "host",
        StopCause::Step => "step",
        StopCause::Rounds => "rounds",
    }
}

/// The cause a recovery's stop `mark` names: a step of the binary lost, as a recovery files a stop
/// when its driver saw no other, for a mark that names none (one set before marks named one) or
/// none this binary knows — as a binary before `rate` reads a mark naming it (realm @nick/craft,
/// node #921).
pub(crate) fn of_mark(mark: &craft_step::recovered::Recovered) -> StopCause {
    mark.cause()
        .and_then(|name| <Cause as clap::ValueEnum>::from_str(name, false).ok())
        .map_or(StopCause::Step, StopCause::from)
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
/// limit replaces any other loss (realm @nick/craft, node #731) — the pace's give-up on the request
/// rate, which the native drivers hand on as their limit, by its own cause (#921) —, else the
/// step's own class.
pub(crate) fn cause_of(lost: Lost, harness: bool, limit: Option<&str>) -> StopCause {
    let seen = limit.map(str::trim).filter(|l| !l.is_empty());
    if harness {
        StopCause::Harness
    } else if seen.is_some_and(craft_step::stop::rate_given_up) {
        StopCause::Rate
    } else if seen.is_some() {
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

    /// The pace's give-up on the request rate, handed on as the limit the loop saw, is filed for
    /// the rate, never the usage limit; a harness refusal still wins (realm @nick/craft, node #921).
    #[test]
    fn a_rate_give_up_is_filed_for_the_rate() {
        let rate = format!(
            " {}: ERROR: 429 Too Many Requests",
            craft_step::stop::RATE_GIVE_UP
        );
        for lost in [Lost::Start, Lost::Step] {
            assert_eq!(cause_of(lost, false, Some(&rate)), StopCause::Rate);
            assert_eq!(cause_of(lost, true, Some(&rate)), StopCause::Harness);
        }
        let usage = format!("weekly; {}", craft_step::stop::RATE_GIVE_UP);
        assert_eq!(cause_of(Lost::Step, false, Some(&usage)), StopCause::Limit);
    }

    #[test]
    fn a_mark_names_the_cause_by_its_name_and_names_a_lost_step_otherwise() {
        use craft_step::recovered::Recovered;
        for c in [
            Cause::Start,
            Cause::Limit,
            Cause::Rate,
            Cause::Harness,
            Cause::Host,
            Cause::Step,
            Cause::Rounds,
        ] {
            let cause = StopCause::from(c);
            let name = clap::ValueEnum::to_possible_value(&c).unwrap();
            assert_eq!(key(cause), name.get_name(), "{c:?}");
            assert_eq!(of_mark(&Recovered::Cause(key(cause).into())), cause);
        }
        for named_none in [Recovered::Flag(true), Recovered::Cause("gone".into())] {
            assert_eq!(of_mark(&named_none), StopCause::Step, "{named_none:?}");
        }
    }
}
