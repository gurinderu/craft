use serde_json::json;

use super::{call, calls_query, defined, defined_query};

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
