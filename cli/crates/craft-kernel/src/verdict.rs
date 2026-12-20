//! Pure review verdict, harm-level severity capping, and verifier quorum decision kernel.

pub mod harm;
pub mod quorum;

pub use harm::{HarmLevel, TestGap, cap_severity, harm_ceiling, hold_test_strength};
pub use quorum::{Vote, VoteDecision, strict_majority, tier_from_votes};

/// Finding severity, ordered from least severe ([`Severity::Info`]) to most severe ([`Severity::Critical`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    /// Canonical title-cased spelling used in findings and reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
            Self::Info => "Info",
        }
    }

    /// Parses an exact title-cased severity name.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Critical" => Some(Self::Critical),
            "High" => Some(Self::High),
            "Medium" => Some(Self::Medium),
            "Low" => Some(Self::Low),
            "Info" => Some(Self::Info),
            _ => None,
        }
    }

    /// Parses a severity name case-insensitively (ASCII).
    #[must_use]
    pub fn parse_ascii_ci(s: &str) -> Option<Self> {
        if s.eq_ignore_ascii_case("critical") {
            Some(Self::Critical)
        } else if s.eq_ignore_ascii_case("high") {
            Some(Self::High)
        } else if s.eq_ignore_ascii_case("medium") {
            Some(Self::Medium)
        } else if s.eq_ignore_ascii_case("low") {
            Some(Self::Low)
        } else if s.eq_ignore_ascii_case("info") {
            Some(Self::Info)
        } else {
            None
        }
    }

    /// Worst-first rank (`0` for `Critical` .. `4` for `Info`), matching `craft-review` sorting.
    #[must_use]
    pub const fn worst_first_rank(self) -> usize {
        match self {
            Self::Critical => 0,
            Self::High => 1,
            Self::Medium => 2,
            Self::Low => 3,
            Self::Info => 4,
        }
    }

    /// Demotes one severity step (`Low` and `Info` clamp to `Info`).
    #[must_use]
    pub const fn demote(self) -> Self {
        match self {
            Self::Critical => Self::High,
            Self::High => Self::Medium,
            Self::Medium => Self::Low,
            Self::Low | Self::Info => Self::Info,
        }
    }

    /// `const`-compatible minimum (less severe of `self` and `other`).
    #[must_use]
    pub const fn min_of(self, other: Self) -> Self {
        if self.worst_first_rank() >= other.worst_first_rank() {
            self
        } else {
            other
        }
    }
}

/// Verification tier assigned to a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    Confirmed,
    Suspected,
    Refuted,
    Unverified,
}

impl Tier {
    /// Canonical lowercase tier name used in serialized findings.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Suspected => "suspected",
            Self::Refuted => "refuted",
            Self::Unverified => "unverified",
        }
    }

    /// Parses a tier string; missing or unknown values map to [`Tier::Unverified`].
    #[must_use]
    pub fn parse(s: Option<&str>) -> Self {
        match s {
            Some("confirmed") => Self::Confirmed,
            Some("suspected") => Self::Suspected,
            Some("refuted") => Self::Refuted,
            _ => Self::Unverified,
        }
    }
}

/// Finding-derived base verdict before incomplete / partial-coverage suffixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseVerdict {
    Approve,
    Warning,
    Block,
}

impl BaseVerdict {
    /// Canonical verdict label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "Approve",
            Self::Warning => "Warning",
            Self::Block => "Block",
        }
    }

    /// Caps `Approve` to `Warning` when `capped` is true; leaves `Warning` and `Block` intact.
    #[must_use]
    pub const fn cap_approve(self, capped: bool) -> Self {
        match (self, capped) {
            (Self::Approve, true) => Self::Warning,
            _ => self,
        }
    }
}

/// One finding's minimal verdict-relevant projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindingVerdict {
    pub tier: Tier,
    pub severity: Severity,
    pub maintainability: bool,
}

/// Run-level caps and completeness flags that shape the final verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VerdictCaps {
    /// Strict maintainability mode: confirmed maintainability at Medium or above blocks.
    pub strict: bool,
    /// At least one asked mechanical gate stayed unknown (`gate_cap`).
    pub gate_cap: bool,
    /// At least one metrics-only coverage gap occurred (`gap_cap`).
    pub gap_cap: bool,
    /// Reduced round: light pass (`depth=light`) or delta re-review (`reduced_cap`).
    pub reduced: bool,
    /// Something the review required did not run (`!not_run.is_empty()`).
    pub incomplete: bool,
    /// Changed code files went unreviewed (`!coverage::gap.is_empty()`).
    pub partial_coverage: bool,
}

/// Final review verdict covering every combination of severity, caps, and coverage suffixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verdict {
    Approve,
    Warning,
    Block,
    Incomplete,
    WarningIncomplete,
    BlockIncomplete,
    ApprovePartialCoverage,
    WarningPartialCoverage,
    BlockPartialCoverage,
}

impl Verdict {
    /// Exact report verdict string rendered by `craft-review`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "Approve",
            Self::Warning => "Warning",
            Self::Block => "Block",
            Self::Incomplete => "INCOMPLETE",
            Self::WarningIncomplete => "Warning (INCOMPLETE)",
            Self::BlockIncomplete => "Block (INCOMPLETE)",
            Self::ApprovePartialCoverage => "Approve (PARTIAL COVERAGE)",
            Self::WarningPartialCoverage => "Warning (PARTIAL COVERAGE)",
            Self::BlockPartialCoverage => "Block (PARTIAL COVERAGE)",
        }
    }

    /// Whether this verdict approves the change (with or without partial coverage).
    #[must_use]
    pub const fn is_approve(self) -> bool {
        matches!(self, Self::Approve | Self::ApprovePartialCoverage)
    }

    /// Whether this verdict blocks the change (even when incomplete or partial coverage).
    #[must_use]
    pub const fn is_block(self) -> bool {
        matches!(
            self,
            Self::Block | Self::BlockIncomplete | Self::BlockPartialCoverage
        )
    }

    /// Whether this verdict marks the run as incomplete.
    #[must_use]
    pub const fn is_incomplete(self) -> bool {
        matches!(
            self,
            Self::Incomplete | Self::WarningIncomplete | Self::BlockIncomplete
        )
    }
}

/// Computes the base verdict from confirmed findings alone (plus strict maintainability mode).
#[must_use]
pub fn findings_base_verdict(findings: &[FindingVerdict], strict: bool) -> BaseVerdict {
    let mut worst = BaseVerdict::Approve;
    for f in findings {
        if f.tier != Tier::Confirmed {
            continue;
        }
        match f.severity {
            Severity::Critical | Severity::High => return BaseVerdict::Block,
            Severity::Medium => {
                if strict && f.maintainability {
                    return BaseVerdict::Block;
                }
                if worst == BaseVerdict::Approve {
                    worst = BaseVerdict::Warning;
                }
            }
            Severity::Low | Severity::Info => {}
        }
    }
    worst
}

/// Computes the complete run verdict from findings and run-level caps.
///
/// Exact precedence matches `craft-review`'s `report::verdict`:
/// 1. Confirmed findings (and strict maintainability escalation) set `Approve`/`Warning`/`Block`.
/// 2. An unknown asked gate (`gate_cap`) caps `Approve` -> `Warning` before `INCOMPLETE`.
/// 3. Missing required work (`incomplete`) produces `INCOMPLETE` / `<W> (INCOMPLETE)` (without
///    `gap_cap`/`reduced` changing `INCOMPLETE` into `Warning (INCOMPLETE)` and without
///    `(PARTIAL COVERAGE)`).
/// 4. Otherwise `gap_cap` and `reduced` (light/delta) cap `Approve` -> `Warning`, and
///    `partial_coverage` appends `(PARTIAL COVERAGE)`.
#[must_use]
pub fn compute_verdict(findings: &[FindingVerdict], caps: VerdictCaps) -> Verdict {
    let after_gate = findings_base_verdict(findings, caps.strict).cap_approve(caps.gate_cap);
    if caps.incomplete {
        return match after_gate {
            BaseVerdict::Approve => Verdict::Incomplete,
            BaseVerdict::Warning => Verdict::WarningIncomplete,
            BaseVerdict::Block => Verdict::BlockIncomplete,
        };
    }
    let after_caps = after_gate.cap_approve(caps.gap_cap || caps.reduced);
    if caps.partial_coverage {
        match after_caps {
            BaseVerdict::Approve => Verdict::ApprovePartialCoverage,
            BaseVerdict::Warning => Verdict::WarningPartialCoverage,
            BaseVerdict::Block => Verdict::BlockPartialCoverage,
        }
    } else {
        match after_caps {
            BaseVerdict::Approve => Verdict::Approve,
            BaseVerdict::Warning => Verdict::Warning,
            BaseVerdict::Block => Verdict::Block,
        }
    }
}

#[cfg(test)]
#[path = "verdict_proptests.rs"]
mod proptests;
