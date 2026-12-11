//! Which files of its part a plan's lenses read (realm @nick/craft, node #934): a judging lens the
//! profile lets read the file; never a metrics-only lens, which reads the graph's numbers.

use super::Plan;
use crate::profile::Profile;

fn plan(lenses: &[&str]) -> Plan {
    serde_json::from_value(serde_json::json!({
        "sizeBucket": "small", "lenses": lenses, "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
        "repoRules": [], "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap()
}

#[test]
fn prose_is_read_by_a_whole_diff_lens_or_security_never_by_a_per_file_or_metrics_lens() {
    let general = Profile::load("general").unwrap();
    for lenses in [&["intent"][..], &["security"], &["complexity", "intent"]] {
        assert!(plan(lenses).reads(&general, "README.md"), "{lenses:?}");
    }
    for lenses in [
        &["correctness"][..],
        &["complexity"],
        &["correctness", "complexity"],
        &[],
    ] {
        assert!(!plan(lenses).reads(&general, "README.md"), "{lenses:?}");
    }
    assert!(plan(&["correctness"]).reads(&general, "x.py"));
    assert!(
        !plan(&["complexity"]).reads(&general, "x.py"),
        "numbers, not the file"
    );
    let rust = Profile::load("rust").unwrap();
    assert!(plan(&["errors"]).reads(&rust, "src/lib.rs"));
}
