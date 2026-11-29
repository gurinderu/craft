//! The JavaScript tests keep their own readers of the record-filing call and the stamp
//! (integrations/shared/workflow-version.mjs): the roster in run-logging.test.mjs is held to the gate through them,
//! so they are held here to the gate's, over the shipped engines and every edge the gate's tests name.

use std::path::Path;

use serde_json::{Value, json};

use super::super::version::{files_run_record, version_stamp};
use crate::js;
use crate::scratch::node;

const EDGES: &[&str] = &[
    "await logRun({})",
    "async function logRun(record) {}",
    "logRun({})",
    "x\nlogRun ({})",
    "x\nlogRun\u{FEFF}({})",
    "x\nlogRun\u{85}({})",
    "obj.logRun(1)",
    "const notlogRun = 1",
    "é.logRun(1); ålogRun(1)",
    "logRun",
    "// const CRAFT_VERSION = '1.2.3'",
    "x\nconst CRAFT_VERSION = '1.2.3'",
    "x\r\nconst CRAFT_VERSION = '1.2.3'",
    "x\rconst CRAFT_VERSION = '1.2.3'",
    "x\u{2028}const CRAFT_VERSION = '1.2.3'",
    "x\u{85}const CRAFT_VERSION = '1.2.3'",
    "const CRAFT_VERSION = 'a\nb'",
    "const CRAFT_VERSION = '1'\nconst CRAFT_VERSION = '2'",
    " const CRAFT_VERSION = '1'",
];

#[test]
fn the_javascript_readers_agree_with_the_gates_over_the_engines_and_the_edges() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../integrations/claude-code/workflows");
    let mut sources: Vec<String> = EDGES.iter().map(|s| (*s).to_owned()).collect();
    for f in crate::skills::inventory::names(&dir, ".js", false).unwrap() {
        sources.push(js::read(&dir.join(f)).unwrap());
    }
    let js = node(
        "integrations/shared/workflow-version.mjs",
        "return words.map(s => [m.filesRunRecord(s), m.versionStamp(s)])",
        &json!(sources),
    );
    let rust: Vec<Value> = sources
        .iter()
        .map(|s| json!([files_run_record(s).unwrap(), version_stamp(s).unwrap()]))
        .collect();
    for (i, src) in sources.iter().enumerate() {
        assert_eq!(
            js[i],
            rust[i],
            "{:?}",
            src.chars().take(80).collect::<String>()
        );
    }
    assert_eq!(js.as_array().map(Vec::len), Some(sources.len()));
}
