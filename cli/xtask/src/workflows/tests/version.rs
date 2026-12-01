//! Every shipped engine carries the manifest's stamp.

use std::path::Path;

use serde_json::Value;

use super::super::version::{Stamps, check, version_stamp};
use crate::js;

const STAMPED: &str =
    "const CRAFT_VERSION = '1.2.3' // x-release-please-version\nreturn await __run()\n";
const PIN: &str = "return await workflow('review', { languages: ['rust'] })\n";

fn one(name: &str, src: &str, version: &str) -> Stamps {
    check(&[(name.to_owned(), src.to_owned())], version).unwrap()
}

#[test]
fn an_engine_with_the_manifests_stamp_passes() {
    let r = one("a.js", STAMPED, "1.2.3");
    assert_eq!(r.oks, ["a.js CRAFT_VERSION 1.2.3 matches the manifest"]);
    assert!(r.failures.is_empty());
}

#[test]
fn an_engine_without_a_stamp_fails_whatever_it_calls() {
    for src in [PIN, "await logRun({ kind: 'workflow' })\n", ""] {
        assert_eq!(
            one("a.js", src, "1.2.3"),
            Stamps {
                failures: vec![
                    "a.js :: carries no CRAFT_VERSION stamp, which every shipped engine must (expected `const CRAFT_VERSION = '1.2.3' // x-release-please-version`)".to_owned()
                ],
                ..Stamps::default()
            },
            "{src:?}"
        );
    }
}

#[test]
fn a_stale_stamp_fails() {
    assert_eq!(
        one("a.js", STAMPED, "9.9.9"),
        Stamps {
            failures: vec![
                "a.js :: CRAFT_VERSION '1.2.3' != plugin.json version '9.9.9'".to_owned()
            ],
            ..Stamps::default()
        }
    );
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
fn a_bundled_engines_banner_stamp_is_read() {
    let bundled = "export const meta = { name: 'x' }\nconst CRAFT_VERSION = '1.0.0' // x-release-please-version\nasync function __run(){return CRAFT_VERSION}\nreturn await __run();\n";
    assert_eq!(version_stamp(bundled).unwrap().as_deref(), Some("1.0.0"));
    assert!(one("x.js", bundled, "1.0.0").failures.is_empty());
}

#[test]
fn every_real_engine_carries_the_manifests_stamp() {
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
        files.len() >= 3,
        "expected at least 3 engines, got {}",
        files.len()
    );
    assert_eq!(
        r.oks.len(),
        files.len(),
        "every engine is checked and passes"
    );
}
