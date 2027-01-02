//! Every name as findings and reports spell it, written out.

use super::*;

#[test]
fn a_severity_is_read_back_from_its_name_and_in_any_case_only_where_asked() {
    for (severity, name) in [
        (Severity::Critical, "Critical"),
        (Severity::High, "High"),
        (Severity::Medium, "Medium"),
        (Severity::Low, "Low"),
        (Severity::Info, "Info"),
    ] {
        assert_eq!(severity.as_str(), name);
        assert_eq!(Severity::parse(name), Some(severity));
        for cased in [name.to_owned(), name.to_lowercase(), name.to_uppercase()] {
            assert_eq!(Severity::parse_ascii_ci(&cased), Some(severity));
        }
        for near in [name.to_lowercase(), format!("{name} ")] {
            assert_eq!(Severity::parse(&near), None, "{near:?}");
        }
    }
    for unknown in ["", "critical ", "Severe"] {
        assert_eq!(Severity::parse(unknown), None);
        assert_eq!(Severity::parse_ascii_ci(unknown), None);
    }
}

#[test]
fn a_harm_is_read_back_from_its_name_and_ranked_worst_first() {
    let names = [
        (HarmLevel::DataLoss, "data-loss"),
        (HarmLevel::Security, "security"),
        (HarmLevel::Outage, "outage"),
        (HarmLevel::Irreversible, "irreversible"),
        (HarmLevel::IntentUnmet, "intent-unmet"),
        (HarmLevel::RepoRule, "repo-rule"),
        (HarmLevel::OperatorRecovery, "operator-recovery"),
        (HarmLevel::SelfHealing, "self-healing"),
        (HarmLevel::Text, "text"),
        (HarmLevel::None, "none"),
    ];
    assert_eq!(HarmLevel::ALL, names.map(|(harm, _)| harm));
    for (rank, (harm, name)) in names.into_iter().enumerate() {
        assert_eq!(harm.as_str(), name);
        assert_eq!(HarmLevel::parse(name), Some(harm));
        assert_eq!(harm.rank(), rank);
        for near in [name.to_uppercase(), format!("{name} ")] {
            assert_eq!(HarmLevel::parse(&near), None, "{near:?}");
        }
    }
    assert_eq!(HarmLevel::parse("Security"), None);
}

#[test]
fn a_verdict_is_spelled_as_the_report_prints_it() {
    for (verdict, name) in [
        (Verdict::Approve, "Approve"),
        (Verdict::Warning, "Warning"),
        (Verdict::Block, "Block"),
        (Verdict::Incomplete, "INCOMPLETE"),
        (Verdict::WarningIncomplete, "Warning (INCOMPLETE)"),
        (Verdict::BlockIncomplete, "Block (INCOMPLETE)"),
        (
            Verdict::ApprovePartialCoverage,
            "Approve (PARTIAL COVERAGE)",
        ),
        (
            Verdict::WarningPartialCoverage,
            "Warning (PARTIAL COVERAGE)",
        ),
        (Verdict::BlockPartialCoverage, "Block (PARTIAL COVERAGE)"),
    ] {
        assert_eq!(verdict.as_str(), name);
    }
    for (base, name) in [
        (BaseVerdict::Approve, "Approve"),
        (BaseVerdict::Warning, "Warning"),
        (BaseVerdict::Block, "Block"),
    ] {
        assert_eq!(base.as_str(), name);
    }
}
