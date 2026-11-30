//! Which workflows must carry the stamp, and whether they do.

use std::path::Path;

use serde_json::Value;

use super::super::version::{Stamps, check, files_run_record, version_stamp};
use crate::js;

const STAMPED: &str = "const CRAFT_VERSION = '1.2.3' // x-release-please-version\nawait logRun({ craftVersion: CRAFT_VERSION })\n";
const UNSTAMPED: &str = "await logRun({ kind: 'workflow' })\n";
const PIN: &str = "return await workflow('review', { languages: ['rust'] })\n";

fn one(name: &str, src: &str, version: &str) -> Stamps {
    check(&[(name.to_owned(), src.to_owned())], version).unwrap()
}

#[test]
fn a_record_filing_workflow_with_a_matching_stamp_passes() {
    let r = one("a.js", STAMPED, "1.2.3");
    assert_eq!(r.oks, ["a.js CRAFT_VERSION 1.2.3 matches the manifest"]);
    assert!(r.failures.is_empty() && r.skipped.is_empty());
}

#[test]
fn a_record_filing_workflow_with_no_stamp_fails_and_a_drifted_stamp_fails() {
    let r = one("a.js", UNSTAMPED, "1.2.3");
    assert_eq!(
        r.failures,
        [
            "a.js :: files a run record but carries no CRAFT_VERSION stamp (expected `const CRAFT_VERSION = '1.2.3' // x-release-please-version`)"
        ]
    );
    assert!(r.skipped.is_empty());
    assert_eq!(
        one("a.js", STAMPED, "9.9.9").failures,
        ["a.js :: CRAFT_VERSION '1.2.3' != plugin.json version '9.9.9'"]
    );
}

#[test]
fn a_pin_that_files_no_record_is_skipped_and_a_stamped_one_is_still_held() {
    let r = one("rust-review.js", PIN, "1.2.3");
    assert_eq!(
        r,
        Stamps {
            skipped: vec!["rust-review.js".to_owned()],
            ..Stamps::default()
        }
    );
    let stamp_only = "const CRAFT_VERSION = '1.2.3' // x-release-please-version\n";
    assert_eq!(one("a.js", stamp_only, "1.2.3").oks.len(), 1);
    assert_eq!(one("a.js", stamp_only, "9.9.9").failures.len(), 1);
}

#[test]
fn log_run_detection_ignores_lookalikes_and_matches_real_calls() {
    for (src, files) in [
        ("await logRun({})", true),
        ("async function logRun(record) {}", true),
        ("logRun({})", true),
        ("x\nlogRun ({})", true),
        ("x\nlogRun\u{FEFF}({})", true),
        ("obj.logRun(1)", false),
        ("const notlogRun = 1", false),
        ("const logRun_ = 1; logRun_(1)", false),
        ("logRun", false),
    ] {
        assert_eq!(files_run_record(src).unwrap(), files, "{src:?}");
    }
}

#[test]
fn only_a_line_leading_declaration_is_a_stamp() {
    assert_eq!(version_stamp(PIN).unwrap(), None);
    assert_eq!(
        version_stamp("// const CRAFT_VERSION = '1.2.3'").unwrap(),
        None
    );
    for src in [
        "x\nconst CRAFT_VERSION = '1.2.3'",
        "x\r\nconst CRAFT_VERSION = '1.2.3'",
        "x\rconst CRAFT_VERSION = '1.2.3'",
        "x\u{2028}const CRAFT_VERSION = '1.2.3'",
    ] {
        assert_eq!(
            version_stamp(src).unwrap().as_deref(),
            Some("1.2.3"),
            "{src:?}"
        );
    }
    assert_eq!(
        version_stamp("const CRAFT_VERSION = '1'\nconst CRAFT_VERSION = '2'")
            .unwrap()
            .as_deref(),
        Some("1")
    );
}

#[test]
fn a_bundled_engines_banner_stamp_and_minified_log_run_are_read() {
    let bundled = "export const meta = { name: 'x' }\nconst CRAFT_VERSION = '1.0.0' // x-release-please-version\nasync function logRun(r){return r}async function __run(){return await logRun({v:CRAFT_VERSION})}\nreturn await __run();\n";
    assert_eq!(version_stamp(bundled).unwrap().as_deref(), Some("1.0.0"));
    assert!(files_run_record(bundled).unwrap());
    assert!(one("x.js", bundled, "1.0.0").failures.is_empty());
}

#[test]
fn every_real_record_filing_workflow_carries_the_manifests_stamp() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("integrations/claude-code/workflows");
    let files: Vec<(String, String)> = crate::skills::inventory::names(&dir, ".js", false)
        .unwrap()
        .into_iter()
        .map(|f| (f.clone(), js::read(&dir.join(&f)).unwrap()))
        .collect();
    let manifest: Value = serde_json::from_str(
        &js::read(&root.join("integrations/claude-code/.claude-plugin/plugin.json")).unwrap(),
    )
    .unwrap();
    let r = check(&files, manifest["version"].as_str().unwrap()).unwrap();
    assert!(r.failures.is_empty(), "{:?}", r.failures);
    assert!(
        r.oks.len() >= 3,
        "expected at least 3 stamped workflows, got {}",
        r.oks.len()
    );
}
