use std::path::Path;

use crate::harness::{Span, file_line, meta_span};
use crate::place::report;
use crate::vlq::{Segment, SourceMap, decode_mappings, decode_vlq, original_position};
use crate::{LookupError, ReadError, locate, position, read};

mod integrity;

/// The checkout: its engines ship in integrations/claude-code/workflows/ beside the sources their maps name.
fn checkout() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

#[test]
fn base64_vlq_numbers_decode_with_their_sign_and_continuation_bits() {
    assert_eq!(decode_vlq("AAAA").unwrap(), [0, 0, 0, 0]);
    assert_eq!(decode_vlq("CDEF").unwrap(), [1, -1, 2, -2]);
    assert_eq!(decode_vlq("gB").unwrap(), [16]);
    assert_eq!(decode_vlq("2HwmB").unwrap(), [123, 616]);
    assert_eq!(
        decode_vlq("A!").unwrap_err().to_string(),
        "not a Base64 VLQ digit: '!'"
    );
    assert_eq!(
        decode_vlq("g").unwrap_err().to_string(),
        "a VLQ number runs past the end of segment 'g'"
    );
}

#[test]
fn mappings_decode_to_absolute_positions_and_a_column_resolves_to_the_segment_at_or_before_it() {
    // line 0: nothing; line 1: col 0 -> src 0 line 0 col 0, col 4 -> src 1 line 2 col 3; line 2: col 2 -> src 1 line 3 col 0
    let mappings = ";AAAA,ICEG;EACH";
    let mapped = |column, origin| Segment {
        column,
        origin: Some(origin),
    };
    assert_eq!(
        decode_mappings(mappings).unwrap(),
        [
            vec![],
            vec![mapped(0, [0, 0, 0]), mapped(4, [1, 2, 3])],
            vec![mapped(2, [1, 3, 0])]
        ]
    );
    let map = SourceMap {
        sources: vec![Some("a.js".into()), Some("b.js".into())],
        mappings: mappings.into(),
        source_root: None,
    };
    let at = |l, c| {
        original_position(&map, l, c)
            .unwrap()
            .map(|o| (o.source, o.line, o.column))
    };
    assert_eq!(at(2, 1), Some(("a.js".into(), 1, 1)));
    assert_eq!(at(2, 9), Some(("b.js".into(), 3, 4)));
    assert_eq!(at(1, 1), None);
    assert_eq!(at(3, 1), None, "before the first segment of its line");
    assert_eq!(at(9, 1), None);
    assert_eq!(at(0, 1), None);
    // A segment of one field names no source and is kept, ending the span before it; one of four after it still
    // counts its source fields from the last mapped one.
    assert_eq!(
        decode_mappings("CAAA,A,CCCC").unwrap(),
        [vec![
            mapped(1, [0, 0, 0]),
            Segment {
                column: 1,
                origin: None
            },
            mapped(2, [1, 1, 1])
        ]]
    );
}

/// The 1-based line and column, in UTF-16 units, of the first `needle` in the shipped `engine`.
fn position_of(engine: &str, needle: &str) -> (usize, usize) {
    let text = std::fs::read_to_string(
        checkout().join(format!("integrations/claude-code/workflows/{engine}.js")),
    )
    .unwrap();
    let (i, line) = text
        .split('\n')
        .enumerate()
        .find(|(_, l)| l.contains(needle))
        .unwrap();
    let column = line
        .get(..line.find(needle).unwrap())
        .unwrap()
        .encode_utf16()
        .count()
        + 1;
    (i + 1, column)
}

#[test]
fn a_position_in_the_review_bundle_reads_back_to_the_engines_own_line_and_to_shared_code() {
    let (line, column) = position_of("review", "runCliReview({args");
    let at = locate(checkout(), "review", line, column).unwrap();
    assert_eq!(at.file, "integrations/claude-code/src/review.js");
    assert!(at.text.as_deref().unwrap().contains("return await runCliReview({ args, agent, parallel, phase, log, budget: runBudget(budget, log) }, CRAFT_VERSION)"));
    let src = std::fs::read_to_string(checkout().join(&at.file)).unwrap();
    let src_line = src.split('\n').nth(at.line - 1).unwrap();
    let units: Vec<u16> = src_line.encode_utf16().collect();
    assert!(
        String::from_utf16_lossy(&units[at.column - 1..]).starts_with("runCliReview("),
        "the very token"
    );
    let (line, column) = position_of("review", "async function drive(");
    let lib = locate(checkout(), "craft:review", line, column).unwrap();
    assert_eq!(lib.file, "integrations/shared/cli-review-steps.mjs");
    assert!(lib.text.unwrap().contains("async function drive("));
}

#[test]
fn the_command_says_plainly_what_it_cannot_read() {
    let banner = report(checkout(), "review", false, 1, 1).unwrap_err();
    assert!(
        banner
            .to_string()
            .contains("maps to no source — the banner"),
        "{banner}"
    );
    let none = report(checkout(), "no-such-engine", false, 1, 1).unwrap_err();
    assert!(
        none.to_string()
            .starts_with("integrations/claude-code/workflows/no-such-engine.js.map is absent"),
        "{none}"
    );
    assert!(matches!(read(checkout(), "", "1:1"), Err(ReadError::Usage)));
    assert!(matches!(
        read(checkout(), "review", "twelve"),
        Err(ReadError::Usage)
    ));
    assert!(matches!(
        read(checkout(), "review", "1:1"),
        Err(ReadError::Lookup(LookupError::NoSource { .. }))
    ));
    assert_eq!(position("workflow.js:12:3"), Some((true, 12, 3)));
    assert_eq!(position("12:3"), Some((false, 12, 3)));
    for bad in [
        "twelve",
        "12",
        "12:",
        ":3",
        "workflow.js:12",
        "a.js:1:2",
        "1:2:3",
        "-1:2",
        "+1:2",
    ] {
        assert_eq!(position(bad), None, "{bad}");
    }
}

const SHAPE: &str = "export const meta = {\n  name: 'x',\n  description: 'a } and a { in a string, `and` \\' quotes',\n  phases: [{ title: 'T', detail: \"d}\" }],\n};\nfunction body(){return 1}\nreturn await __run();";

#[test]
fn decimal_coordinates_stop_at_usize_max() {
    let max = usize::MAX;
    let beyond = max as u128 + 1;
    assert_eq!(position(&format!("{max}:{max}")), Some((false, max, max)));
    assert_eq!(position(&format!("workflow.js:{beyond}:1")), None);
    assert_eq!(position(&format!("1:{beyond}")), None);
}

#[test]
fn map_reads_keep_the_underlying_json_and_io_errors() {
    use std::error::Error;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("workflows");
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("bad.js.map");
    std::fs::write(&file, "{").unwrap();
    let malformed = read(root.path(), "bad", "1:1").unwrap_err();
    assert!(
        malformed
            .source()
            .unwrap()
            .downcast_ref::<serde_json::Error>()
            .unwrap()
            .is_eof()
    );
    std::fs::write(&file, [0xff]).unwrap();
    let unreadable = locate(root.path(), "bad", 1, 1).unwrap_err();
    assert_eq!(
        unreadable
            .source()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .unwrap()
            .kind(),
        std::io::ErrorKind::InvalidData
    );
}

#[test]
fn harness_shift_refuses_the_first_unrepresentable_file_line() {
    let root = map_less(); // meta occupies four lines: the shift is three.
    let max = usize::MAX;
    let lookup = |line| read(root.path(), "fenced", &format!("workflow.js:{line}:1")).unwrap_err();
    assert!(
        matches!(lookup(max - 3), ReadError::Lookup(LookupError::PastEnd { line, .. }) if line == max)
    );
    assert!(
        matches!(lookup(max - 2), ReadError::Lookup(LookupError::LineOverflow(line)) if line == max - 2)
    );
}

#[test]
fn both_reads_of_an_unreadable_shipped_engine_name_the_file_and_keep_the_io_cause() {
    use std::error::Error;
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("workflows/bad.js");
    std::fs::create_dir_all(&file).unwrap();
    let expected = std::fs::read(&file).unwrap_err();
    for at in ["workflow.js:1:1", "1:1"] {
        let error = read(root.path(), "bad", at).unwrap_err();
        assert_eq!(error.to_string(), format!("workflows/bad.js: {expected}"));
        let cause = error
            .source()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .unwrap();
        assert_eq!(cause.kind(), expected.kind());
        assert_eq!(cause.raw_os_error(), expected.raw_os_error());
    }
}

#[test]
fn the_meta_statement_spans_its_lines_braces_and_quotes_inside_its_strings_included() {
    assert_eq!(meta_span(SHAPE), Some(Span { start: 1, end: 5 }));
    assert_eq!(
        meta_span(&format!("// lead\n{SHAPE}")),
        Some(Span { start: 2, end: 6 })
    );
    assert_eq!(meta_span("function f(){}"), None);
    let commented = "export const meta = { // a } here\n  a: 1, /* } */\n}\nx()";
    assert_eq!(
        meta_span(commented),
        Some(Span { start: 1, end: 3 }),
        "comments are skipped"
    );
}

#[test]
fn a_harness_line_after_meta_is_the_file_line_shifted_by_the_meta_lines_less_the_wrapper_line() {
    assert_eq!(
        file_line(SHAPE, 2).unwrap(),
        6,
        "the body line right after a five-line meta"
    );
    assert_eq!(file_line(SHAPE, 3).unwrap(), 7);
    assert!(matches!(
        file_line(SHAPE, 1),
        Err(LookupError::WrapperLine(1))
    ));
    assert_eq!(
        file_line(&format!("// lead\n{SHAPE}"), 1).unwrap(),
        1,
        "a line before meta is not shifted"
    );
    assert_eq!(
        file_line("function f(){}", 1).unwrap(),
        1,
        "no meta, no shift"
    );
}

#[test]
fn a_workflow_js_position_is_the_harness_numbering_of_the_real_bundle() {
    // The build puts the version stamp immediately after meta: wrapper line 1, stamp line 2.
    let (stamp, _) = position_of("review", "const CRAFT_VERSION =");
    let (line, column) = position_of("review", "async function drive(");
    let harness = 2 + (line - stamp);
    let via_harness = report(checkout(), "review", true, harness, column).unwrap();
    assert_eq!(
        via_harness,
        report(checkout(), "review", false, line, column).unwrap()
    );
    assert!(
        via_harness[0].starts_with("integrations/shared/cli-review-steps.mjs:"),
        "{via_harness:?}"
    );
    let wrapper = report(checkout(), "review", true, 1, 1).unwrap_err();
    assert!(
        wrapper.to_string().contains("stands in for meta"),
        "{wrapper}"
    );
}

/// A map-less engine — one built with `SOURCE_MAPS` off ships none (realm @nick/craft, #348) — in a checkout of its
/// own: a multi-line meta, a short line and one of hundreds of characters.
fn map_less() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("integrations/claude-code/workflows");
    std::fs::create_dir_all(&dir).unwrap();
    let body = [
        "export const meta = {",
        "  name: 'fenced',",
        "  description: 'a fenced engine',",
        "}",
        "",
        "/** @param {string} text */",
        "function parseOptions(text) {",
        "  return text.trim()",
        "}",
        &format!("const LONG = '{}🦀{}'", "x".repeat(200), "y".repeat(200)),
        "return parseOptions(LONG)",
        "",
    ]
    .join("\n");
    std::fs::write(dir.join("fenced.js"), body).unwrap();
    root
}

#[test]
fn a_map_less_engine_is_pointed_at_its_own_shifted_file_line_with_that_lines_text() {
    let root = map_less();
    // Wrapper, blank, doc comment, then the function on harness line 4.
    let via_harness = report(root.path(), "fenced", true, 4, 10).unwrap();
    assert_eq!(
        via_harness,
        [
            "integrations/claude-code/workflows/fenced.js:7:10",
            "  function parseOptions(text) {",
            "  (no source map ships for integrations/claude-code/workflows/fenced.js: it is not bundled, so this is its own line)",
        ]
    );
    for named in [
        "craft:fenced",
        "craft-review:fenced",
        "craft-review:fenced.js",
    ] {
        assert_eq!(
            report(root.path(), named, false, 7, 10).unwrap(),
            via_harness,
            "{named}"
        );
    }
    for other in ["craft-reviewer:fenced", "my-craft-review:fenced"] {
        report(root.path(), other, false, 7, 10).unwrap_err();
    }
    assert!(matches!(
        report(root.path(), "fenced", true, 1, 1),
        Err(LookupError::WrapperLine(1))
    ));
    let past = report(root.path(), "fenced", false, 99, 1).unwrap_err();
    assert_eq!(
        past.to_string(),
        "line 99 is past the end of integrations/claude-code/workflows/fenced.js (12 lines)"
    );
}

#[test]
fn a_long_line_is_cut_to_a_window_of_utf16_units_around_the_column() {
    let root = map_less();
    let shown = report(root.path(), "fenced", false, 10, 200).unwrap();
    // Columns 140..=299: 75 x's, two units for 🦀, and 83 y's.
    assert_eq!(
        shown[1],
        format!("  …{}🦀{}…", "x".repeat(75), "y".repeat(83))
    );
    let start = report(root.path(), "fenced", false, 10, 1).unwrap();
    assert_eq!(start[1], format!("  const LONG = '{}…", "x".repeat(86)));
}

/// What the gate's JavaScript reader gives under `root` for each `[engine, line, column]`: `[file, line, column, text]`,
/// or `[why]` where it throws.
fn js_locate(root: &Path, asked: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let script = "const { pathToFileURL } = await import('node:url');\
        const { locate } = await import(pathToFileURL(process.argv[1]).href);\
        const [root, asked] = [process.argv[2], JSON.parse(process.argv[3])];\
        console.log(JSON.stringify(asked.map(([e, l, c]) => { try { const a = locate(root, e, l, c); return [a.file, a.line, a.column, a.text]; } catch (err) { return [String(err.message)]; } })))";
    let ran = std::process::Command::new("node")
        .args(["--input-type=module", "-e", script])
        .arg(checkout().join("integrations/shared/engine-locate.mjs"))
        .arg(root)
        .arg(serde_json::Value::from(asked.to_vec()).to_string())
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    serde_json::from_slice(&ran.stdout).unwrap()
}

/// The gate keeps a JavaScript reader of the same maps for its own messages (integrations/shared/engine-locate.mjs,
/// read by built-sandbox-names.mjs): over sampled positions of every shipped map, the two read the same place.
#[test]
fn the_gates_javascript_reader_reads_every_shipped_map_as_this_one() {
    let dir = checkout().join("integrations/claude-code/workflows");
    let mut asked = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        let Some(engine) = name.strip_suffix(".js.map") else {
            continue;
        };
        let text = std::fs::read_to_string(dir.join(format!("{engine}.js"))).unwrap();
        for (i, line) in text.split('\n').enumerate().step_by(5) {
            let n = line.encode_utf16().count();
            for column in [1, 3, n / 4 + 1, n / 3 + 1, n / 2 + 1, n + 1] {
                asked.push(serde_json::json!([engine, i + 1, column]));
            }
        }
    }
    let js = js_locate(checkout(), &asked);
    assert!(asked.len() > 200, "{} positions", asked.len());
    for (a, j) in asked.iter().zip(&js) {
        let (e, l, c) = (
            a[0].as_str().unwrap(),
            a[1].as_u64().unwrap(),
            a[2].as_u64().unwrap(),
        );
        let ours = match locate(
            checkout(),
            e,
            usize::try_from(l).unwrap(),
            usize::try_from(c).unwrap(),
        ) {
            Ok(p) => serde_json::json!([p.file, p.line, p.column, p.text]),
            Err(why) => serde_json::json!([why.to_string()]),
        };
        assert_eq!(&ours, j, "{a}");
    }
}
