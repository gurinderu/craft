use craft_store::js::{Js, parse};

use crate::TriageError;

use super::*;

fn at(source: &str, location: &str, title: &str) -> Finding {
    let o = Obj::new()
        .with("title", Js::str(title))
        .with("location", Js::str(location))
        .with("source", Js::str(source));
    Finding(o)
}

/// The `required` list of `path` in the schema file `name`.
fn required(name: &str, path: &[&str]) -> Vec<String> {
    let file = format!(
        "{}/../../../content/schemas/{name}.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let schema = parse(&std::fs::read_to_string(file).unwrap()).unwrap();
    let node = path.iter().fold(&schema, |v, k| field::at(v, k));
    let list = field::at(node, "required").as_arr().unwrap();
    list.iter()
        .map(|k| k.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_fields_read_are_the_ones_the_raw_schema_requires() {
    assert_eq!(required("triage-raw", &[]), ANSWER_FIELDS);
    assert_eq!(
        required("triage-raw", &["properties", "findings", "items"]),
        FIELDS
    );
}

#[test]
fn a_report_source_is_a_known_engine_trimmed_else_report() {
    assert_eq!(report_source(Some(" audit ")), "audit");
    assert_eq!(report_source(Some(" rust-audit ")), "rust-audit");
    assert_eq!(report_source(Some("\u{feff}review")), "review");
    assert_eq!(report_source(Some("weird")), "report");
    assert_eq!(report_source(Some("")), "report");
    assert_eq!(report_source(None), "report");
}

/// A content file's text, as the triage reads it.
fn content(name: &str) -> String {
    let file = format!("{}/../../../content/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(file).unwrap()
}

#[test]
fn the_gatherer_is_told_every_report_source_it_may_set() {
    let prompt = content("prompts/triage-gather-report.md");
    let schema = parse(&content("schemas/triage-raw.schema.json")).unwrap();
    let path = ["properties", "source", "description"];
    let said = path.iter().fold(&schema, |v, k| field::at(v, k));
    let listed: Vec<&str> = said.as_str().unwrap().split(" | ").collect();
    for source in REPORT_SOURCES {
        assert!(prompt.contains(&format!("\"{source}\"")), "{source}");
        assert!(listed.contains(&source), "{source}");
    }
}

#[test]
fn the_id_is_source_location_title_with_no_loc_for_none() {
    assert_eq!(
        id_of(&at("review", "src/a.rs:1", "t")),
        "review::src/a.rs:1::t"
    );
    assert_eq!(id_of(&at("review", "", "t")), "review::no-loc::t");
    assert_eq!(id_of(&Finding(Obj::new())), "undefined::no-loc::undefined");
}

fn threaded(location: &str, title: &str, thread: &str) -> Finding {
    Finding(
        at("github-pr", location, title)
            .0
            .with("thread_id", Js::str(thread)),
    )
}

#[test]
fn two_threads_sharing_an_id_each_take_their_thread_on_it() {
    let raw = [
        threaded("src/a.rs:1", "t", "T1"),
        threaded("src/a.rs:1", "t", "T2"),
        threaded("src/a.rs:1", "t", "T1"),
        threaded("src/a.rs:1", "t", ""),
        threaded("src/b.rs:1", "t", "T3"),
    ];
    assert_eq!(
        stable_ids(&raw),
        [
            "github-pr::src/a.rs:1::t::T1",
            "github-pr::src/a.rs:1::t::T2",
            "github-pr::src/a.rs:1::t::T1",
            "github-pr::src/a.rs:1::t",
            "github-pr::src/b.rs:1::t",
        ]
    );
}

#[test]
fn an_id_one_thread_or_none_holds_is_the_plain_id() {
    for threads in [["T1", "T1"], ["T1", ""], ["", "T1"], ["", ""]] {
        let raw = threads.map(|t| threaded("src/a.rs:1", "t", t));
        assert_eq!(
            stable_ids(&raw),
            ["github-pr::src/a.rs:1::t", "github-pr::src/a.rs:1::t"],
            "{threads:?}"
        );
    }
}

/// The PR gatherer's prompt: one finding per open thread, its node id, never one per comment.
#[test]
fn the_pr_gatherer_reads_open_threads_and_gives_each_its_node_id() {
    let prompt = content("prompts/triage-gather-pr.md");
    for said in [
        "reviewThreads(first:100, after:$endCursor)",
        "pageInfo { hasNextPage endCursor }",
        "isResolved",
        "isOutdated",
        "comments(first:1)",
        "thread_id = the thread's node `id`",
        "a reply is never a finding of its own",
    ] {
        assert!(prompt.contains(said), "{said}");
    }
    assert!(!prompt.contains("/comments --paginate"), "{prompt}");
}

#[test]
fn a_location_names_its_file_and_line() {
    let parts = |s: &str| location_parts(s);
    assert_eq!(parts("src/a.rs:10"), ("src/a.rs".into(), 10));
    assert_eq!(parts(" src/a.rs:10:4 "), ("src/a.rs".into(), 10));
    assert_eq!(parts("src/a.rs:10-12"), ("src/a.rs".into(), 10));
    assert_eq!(parts("a:1:2:3"), ("a:1".into(), 2));
    assert_eq!(parts("a:b:3"), ("a:b".into(), 3));
    assert_eq!(parts("src/a.rs"), ("src/a.rs".into(), 0));
    assert_eq!(parts("PR-level"), (String::new(), 0));
    assert_eq!(parts("crate/module"), ("crate/module".into(), 0));
    assert_eq!(parts(""), (String::new(), 0));
    assert_eq!(parts(":3"), (String::new(), 0));
    assert_eq!(parts("two words.rs:3"), (String::new(), 0));
    // U+0085 is no whitespace to JavaScript: the location keeps it.
    assert_eq!(parts("a.rs\u{85}"), ("a.rs\u{85}".into(), 0));
    // JavaScript's `\d` is ASCII: other digits leave the whole location a path.
    assert_eq!(parts("src/a.rs:١٢"), ("src/a.rs:١٢".into(), 0));
    assert_eq!(parts("a.rs:12:٣"), ("a.rs:12:٣".into(), 0));
}

#[test]
fn severities_rank_critical_first_and_unknown_last() {
    assert_eq!(severity_rank("Critical"), 0);
    assert_eq!(severity_rank(" low "), 3);
    assert_eq!(severity_rank("INFO"), 4);
    assert_eq!(severity_rank("bad"), 5);
}

#[test]
fn a_gathered_answer_is_read_with_its_source_on_each_finding() {
    let f = r#"{"title":"t","severity":"Low","location":"","detail":"d","proposed_fix":"","thread_id":""}"#;
    let answer = parse(&format!(r#"{{"source":" review ","findings":[{f}]}}"#)).unwrap();
    let g = Gathered::read(&answer, true).unwrap();
    assert_eq!(g.source, "review");
    let sourced: Vec<Finding> = g.sourced().collect();
    assert_eq!(
        Js::Obj(sourced[0].0.clone()).compact(),
        format!("{},\"source\":\"review\"}}", f.trim_end_matches('}'))
    );
    assert_eq!(Gathered::read(&answer, false).unwrap().source, " review ");
}

#[test]
fn a_gathered_answer_missing_what_the_schema_requires_is_refused() {
    for bad in [
        r#"{"findings":[]}"#,
        r#"{"source":"r","findings":"x"}"#,
        r#"{"source":"r","findings":[1]}"#,
        r#"{"source":"r","findings":[{"title":"t"}]}"#,
        r#"{"source":1,"findings":[]}"#,
        r#"{"source":"r","findings":[{"severity":"Low","title":5,"location":"","detail":"d","proposed_fix":"","thread_id":""}]}"#,
        r#"[{"source":"r","findings":[]}]"#,
        r#""report""#,
        r#"{"source":"r","findings":[{"severity":"Low","title":"t","location":"","detail":"d","proposed_fix":""}]}"#,
    ] {
        let read = Gathered::read(&parse(bad).unwrap(), true);
        assert!(matches!(read, Err(TriageError::Answer { .. })), "{bad}");
    }
}

#[test]
fn an_unpaired_surrogate_is_kept_in_the_id_and_the_answer() {
    let answer = parse(
        r#"{"source":"src\ud800","findings":[
            {"severity":"Low","title":"t\ud800","location":"","detail":"d","proposed_fix":"","thread_id":""},
            {"severity":"Low","title":"t\ud801","location":"","detail":"d","proposed_fix":"","thread_id":""}]}"#,
    )
    .unwrap();
    let g = Gathered::read(&answer, false).unwrap();
    assert_eq!(
        g.source,
        JsString::from_utf16(vec![0x73, 0x72, 0x63, 0xd800])
    );
    let ids: Vec<JsString> = g.sourced().map(|f| id_of(&f)).collect();
    assert_ne!(ids[0], ids[1]);
    let want: Vec<u16> = "src\u{fffd}::no-loc::t".encode_utf16().collect();
    let mut want = want;
    want[3] = 0xd800;
    want.push(0xd800);
    assert_eq!(ids[0], JsString::from_utf16(want));
    assert_eq!(Gathered::read(&answer, true).unwrap().source, "report");
}
