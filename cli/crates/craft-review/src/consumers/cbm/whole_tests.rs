use std::time::{Duration, Instant};

use serde_json::json;

use super::{WHOLE_ROWS, call, calls_query, defined, defined_query};
use crate::consumers::cbm::{Cbm, CbmError};
use crate::gate::tests::exe;

/// A stand-in graph whose every question prints the file `answer` after `sleep` seconds.
fn graph(t: &std::path::Path, answer: &str, sleep: u32) -> Cbm {
    let file = t.join("answer.json");
    std::fs::write(&file, answer).unwrap();
    let tool = t.join("cbm");
    let script = format!("#!/bin/sh\nsleep {sleep}\ncat '{}'\n", file.display());
    exe::write_executable(&tool, &script).unwrap();
    Cbm::new(&tool.display().to_string())
}

fn rows(n: usize) -> String {
    let row = r#"["f","a.rs","1"]"#;
    format!("{{\"rows\":[{}]}}", vec![row; n].join(","))
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

#[test]
fn an_answer_is_cut_when_the_graph_says_it_has_more_or_truncated_it_or_holds_a_row_past_the_keep() {
    let t = tempfile::tempdir().unwrap();
    let cut = |answer: &str| graph(t.path(), answer, 0).defined("p", later()).unwrap();
    let whole = cut(&rows(WHOLE_ROWS));
    assert_eq!((whole.rows.len(), whole.cut), (WHOLE_ROWS, false));
    let over = cut(&rows(WHOLE_ROWS + 1));
    assert_eq!((over.rows.len(), over.cut), (WHOLE_ROWS, true));
    for flag in ["has_more", "truncated"] {
        let said = cut(&format!(r#"{{"{flag}":true,"rows":[]}}"#));
        assert!(said.cut, "{flag}");
    }
    let none = graph(t.path(), r#"{"columns":[]}"#, 0).calls_into("p", later());
    assert_eq!(
        none.unwrap_err().to_string(),
        "query_graph: its answer holds no rows"
    );
}

#[test]
fn a_question_cut_by_what_is_left_of_the_budget_ran_out_of_the_budget_not_its_own_limit() {
    let t = tempfile::tempdir().unwrap();
    let slow = graph(t.path(), &rows(1), 5);
    let soon = Instant::now() + Duration::from_millis(300);
    assert_eq!(slow.defined("p", soon).unwrap_err(), CbmError::TimeBound);
    let own = Cbm {
        timeout: Duration::from_millis(300),
        ..slow
    };
    assert!(matches!(
        own.defined("p", later()),
        Err(CbmError::Timeout(_))
    ));
}

#[test]
fn a_row_reads_its_cells_by_place_numbers_as_the_graph_prints_them() {
    let d = defined(&json!(["f", "src/a.rs", "12"])).unwrap();
    assert_eq!(
        (d.name.as_str(), d.file.as_str(), d.line),
        ("f", "src/a.rs", 12)
    );
    let c = call(&json!(["f", "src/a.rs", 12, "src/b.rs", "3"])).unwrap();
    assert_eq!((c.caller_file.as_str(), c.count), ("src/b.rs", 3));
    assert_eq!(c.callee, d);
    for bad in [
        json!(["f", "src/a.rs"]),
        json!(["", "src/a.rs", "1"]),
        json!(["f", "src/a.rs", "x"]),
    ] {
        assert!(defined(&bad).is_none(), "{bad}");
    }
    assert!(call(&json!(["f", "a", "1", null, "2"])).is_none());
    assert!(call(&json!(["f", "a", "1", "b", "many"])).is_none());
}

#[test]
fn each_question_asks_one_row_past_its_keep_so_a_cut_shows() {
    for q in [defined_query(), calls_query()] {
        assert!(q.ends_with("LIMIT 40001"), "{q}");
        assert!(q.contains("f.cognitive IS NOT NULL"), "{q}");
    }
    assert!(calls_query().contains("c.file_path, count(r)"));
}
