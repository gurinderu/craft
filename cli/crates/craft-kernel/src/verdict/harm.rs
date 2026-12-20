//! Pure harm-level severity capping and test-strength hold rules
//! (realm `@nick/craft`, nodes #379, #527, #895, #986, #1047).

use super::Severity;

/// Named harm categories, ordered worst-first for deduplication and panel-harm ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HarmLevel {
    DataLoss,
    Security,
    Outage,
    Irreversible,
    IntentUnmet,
    RepoRule,
    OperatorRecovery,
    SelfHealing,
    Text,
    None,
}

impl HarmLevel {
    /// All ten harm levels in worst-first order.
    pub const ALL: [Self; 10] = [
        Self::DataLoss,
        Self::Security,
        Self::Outage,
        Self::Irreversible,
        Self::IntentUnmet,
        Self::RepoRule,
        Self::OperatorRecovery,
        Self::SelfHealing,
        Self::Text,
        Self::None,
    ];

    /// Canonical wire string for this harm level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DataLoss => "data-loss",
            Self::Security => "security",
            Self::Outage => "outage",
            Self::Irreversible => "irreversible",
            Self::IntentUnmet => "intent-unmet",
            Self::RepoRule => "repo-rule",
            Self::OperatorRecovery => "operator-recovery",
            Self::SelfHealing => "self-healing",
            Self::Text => "text",
            Self::None => "none",
        }
    }

    /// Parses a canonical harm-level string.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "data-loss" => Some(Self::DataLoss),
            "security" => Some(Self::Security),
            "outage" => Some(Self::Outage),
            "irreversible" => Some(Self::Irreversible),
            "intent-unmet" => Some(Self::IntentUnmet),
            "repo-rule" => Some(Self::RepoRule),
            "operator-recovery" => Some(Self::OperatorRecovery),
            "self-healing" => Some(Self::SelfHealing),
            "text" => Some(Self::Text),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    /// Maximum severity allowed for this harm level.
    #[must_use]
    pub const fn ceiling(self) -> Severity {
        match self {
            Self::DataLoss
            | Self::Security
            | Self::Outage
            | Self::Irreversible
            | Self::IntentUnmet
            | Self::RepoRule => Severity::Critical,
            Self::OperatorRecovery => Severity::Medium,
            Self::SelfHealing | Self::Text | Self::None => Severity::Low,
        }
    }

    /// Worst-first rank (`0` for `DataLoss` .. `9` for `None`).
    #[must_use]
    pub const fn rank(self) -> usize {
        match self {
            Self::DataLoss => 0,
            Self::Security => 1,
            Self::Outage => 2,
            Self::Irreversible => 3,
            Self::IntentUnmet => 4,
            Self::RepoRule => 5,
            Self::OperatorRecovery => 6,
            Self::SelfHealing => 7,
            Self::Text => 8,
            Self::None => 9,
        }
    }

    /// Whether this harm level is exempt from the test-strength-at-correct-code Low hold.
    #[must_use]
    pub const fn is_never_held(self) -> bool {
        matches!(self, Self::Security | Self::DataLoss)
    }
}

/// Test-gap classification reported by the `tests` lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TestGap {
    /// Not a `tests`-lens test-gap finding.
    None,
    /// No test exercises the changed behaviour at all.
    Missing,
    /// A test exists but still passes under a named regression.
    WeakAssertion,
}

/// Computes the harm-cap severity ceiling for `(harm, test_gap)`.
///
/// - A weak assertion naming its regression is capped at `Medium` (or lower if its harm ceiling
///   is already below `Medium`).
/// - A missing test on `intent-unmet` is capped at `Medium`.
/// - Any other known harm level caps at `level.ceiling()`.
/// - No known harm level and not a weak assertion leaves severity uncapped (`None`).
#[must_use]
pub const fn harm_ceiling(harm: Option<HarmLevel>, test_gap: TestGap) -> Option<Severity> {
    match (harm, test_gap) {
        (Some(level), TestGap::WeakAssertion) => Some(level.ceiling().min_of(Severity::Medium)),
        (None, TestGap::WeakAssertion) | (Some(HarmLevel::IntentUnmet), TestGap::Missing) => {
            Some(Severity::Medium)
        }
        (Some(level), TestGap::None | TestGap::Missing) => Some(level.ceiling()),
        (None, TestGap::None | TestGap::Missing) => None,
    }
}

/// Applies the test-strength-at-correct-code hold at [`Severity::Low`].
///
/// Findings carrying a `security` or `data-loss` harm (`has_kept_harm`) or missing-test status
/// (`is_missing`) are never held.
#[must_use]
pub const fn hold_test_strength(
    severity: Severity,
    test_strength_only: bool,
    has_kept_harm: bool,
    is_missing: bool,
) -> Severity {
    if test_strength_only && !has_kept_harm && !is_missing {
        severity.min_of(Severity::Low)
    } else {
        severity
    }
}

/// Full severity capping pipeline: harm cap (unless `strict_maint` exempts it), followed by the
/// test-strength-at-correct-code hold at `Low`.
#[must_use]
pub const fn cap_severity(
    raw: Severity,
    harm: Option<HarmLevel>,
    test_strength_only: bool,
    test_gap: TestGap,
    strict_maint: bool,
) -> Severity {
    let after_harm = if strict_maint {
        raw
    } else if let Some(top) = harm_ceiling(harm, test_gap) {
        raw.min_of(top)
    } else {
        raw
    };
    let kept_harm = match harm {
        Some(level) => level.is_never_held(),
        None => false,
    };
    hold_test_strength(
        after_harm,
        test_strength_only,
        kept_harm,
        matches!(test_gap, TestGap::Missing),
    )
}
