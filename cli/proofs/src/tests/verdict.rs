use craft_kernel::verdict::{
    FindingVerdict, Tier, VerdictCaps, compute_verdict, findings_base_verdict,
};

use super::harm::SEVERITIES;
use crate::specs::verdict as spec;

const TIERS: [Tier; 4] = [
    Tier::Confirmed,
    Tier::Suspected,
    Tier::Refuted,
    Tier::Unverified,
];

fn caps() -> impl Iterator<Item = VerdictCaps> {
    (0u8..64).map(|bits| VerdictCaps {
        strict: bits & 1 != 0,
        gate_cap: bits & 2 != 0,
        gap_cap: bits & 4 != 0,
        reduced: bits & 8 != 0,
        incomplete: bits & 16 != 0,
        partial_coverage: bits & 32 != 0,
    })
}

fn findings() -> Vec<FindingVerdict> {
    let mut all = Vec::new();
    for tier in TIERS {
        for severity in SEVERITIES {
            for maintainability in [false, true] {
                all.push(FindingVerdict {
                    tier,
                    severity,
                    maintainability,
                });
            }
        }
    }
    all
}

fn judge(findings: &[FindingVerdict]) {
    for caps in caps() {
        let verdict = compute_verdict(findings, caps);
        assert_eq!(
            verdict,
            spec::expected_verdict(findings, caps),
            "{findings:?} {caps:?}"
        );
        assert!(
            spec::guarantees_hold(findings, caps, verdict),
            "{findings:?} {caps:?} -> {verdict:?}"
        );
        assert_eq!(
            findings_base_verdict(findings, caps.strict),
            spec::expected_base(findings, caps.strict)
        );
    }
}

#[test]
fn every_run_of_up_to_two_findings_gets_its_tables_verdict_under_every_cap() {
    judge(&[]);
    for a in findings() {
        judge(&[a]);
        for b in findings() {
            judge(&[a, b]);
        }
    }
}
