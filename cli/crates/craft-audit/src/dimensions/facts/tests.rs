use craft_review::consumers::Whole;
use craft_review::consumers::cbm::{Call, Defined, Rows};

use super::architecture::{cycles, dir, edges, text};
use super::callers::{From, dead_code, test_health, uncalled};
use super::{Audited, listed};

fn def(name: &str, file: &str, line: u32) -> Defined {
    Defined {
        name: name.into(),
        file: file.into(),
        line,
    }
}

fn call(callee: &Defined, from: &str, count: u64) -> Call {
    Call {
        callee: callee.clone(),
        caller_file: from.into(),
        count,
    }
}

fn rows<T>(rows: Vec<T>) -> Rows<T> {
    Rows {
        rows,
        cut: false,
        unreadable: 0,
    }
}

fn whole(defined: Vec<Defined>, calls: Vec<Call>) -> Whole {
    Whole {
        defined: Ok(rows(defined)),
        calls: Ok(rows(calls)),
        unindexed: Vec::new(),
        unindexed_cut: false,
    }
}

fn audited(files: &[&str]) -> Audited {
    files.iter().map(|f| (*f).to_owned()).collect()
}

#[test]
fn a_files_directory_is_its_parent_and_the_root_is_dot() {
    assert_eq!(dir("src/a/b.rs"), "src/a");
    assert_eq!(dir("main.rs"), ".");
}

#[test]
fn calls_between_directories_are_summed_test_files_same_directory_and_unaudited_ones_aside() {
    let (a, b) = (def("a", "x/a.rs", 1), def("b", "y/b.rs", 1));
    let w = whole(
        vec![],
        vec![
            call(&b, "x/a.rs", 2),
            call(&b, "x/c.rs", 3),
            call(&a, "x/c.rs", 9),
            call(&b, "tests/t.rs", 5),
            call(&a, "vendor/v.rs", 5),
        ],
    );
    let got = edges(&w, &audited(&["x/a.rs", "x/c.rs", "y/b.rs", "tests/t.rs"]));
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[&("x".to_owned(), "y".to_owned())], 5);
}

#[test]
fn a_cycle_is_each_set_of_directories_reaching_one_another_largest_first() {
    let pair = |a: &str, b: &str| ((a.to_owned(), b.to_owned()), 1);
    let e = [
        pair("a", "b"),
        pair("b", "c"),
        pair("c", "a"),
        pair("d", "e"),
        pair("e", "d"),
        pair("c", "f"),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        cycles(&e),
        [vec!["a", "b", "c"], vec!["d", "e"]]
            .iter()
            .map(|c| c.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
    let acyclic = [pair("a", "b"), pair("b", "c")].into_iter().collect();
    assert!(cycles(&acyclic).is_empty());
}

#[test]
fn the_architecture_text_lists_edges_most_calls_first_its_cycles_weakest_edge_first() {
    let (a, b) = (def("a", "x/a.rs", 1), def("b", "y/b.rs", 1));
    let w = whole(vec![], vec![call(&b, "x/a.rs", 7), call(&a, "y/b.rs", 2)]);
    let t = text(&w, &audited(&["x/a.rs", "y/b.rs"]));
    assert!(t.contains("2 edge(s) over 2 directories"), "{t}");
    let first = t.find("`x` → `y`: 7").unwrap();
    assert!(first < t.find("`y` → `x`: 2").unwrap(), "{t}");
    assert!(t.contains("1 set(s)"), "{t}");
    assert!(
        t.contains("its weakest edges: `y` → `x`: 2 call(s); `x` → `y`: 7"),
        "{t}"
    );
    let failed = Whole {
        calls: Err("boom".into()),
        ..w
    };
    assert_eq!(
        text(&failed, &audited(&[])),
        "The graph's calls could not be read: boom.\n"
    );
}

#[test]
fn a_function_uncalled_from_code_or_from_tests_is_told_apart_main_and_test_files_aside() {
    let (used, dead, main, helper) = (
        def("used", "src/a.rs", 1),
        def("dead", "src/a.rs", 9),
        def("main", "src/main.rs", 1),
        def("helper", "tests/h.rs", 1),
    );
    let calls = vec![call(&used, "src/b.rs", 1), call(&dead, "tests/t.rs", 1)];
    let files = audited(&["src/a.rs", "src/main.rs", "tests/h.rs"]);
    let all = [used.clone(), dead.clone(), main, helper];
    assert_eq!(uncalled(&all, &calls, &files, From::Code), [dead]);
    assert_eq!(uncalled(&all, &calls, &files, From::Tests), [used]);
}

#[test]
fn the_dead_code_and_test_health_texts_count_what_they_list_and_name_the_graphs_gaps() {
    let (used, dead) = (def("used", "src/a.rs", 1), def("dead", "src/a.rs", 9));
    let mut w = whole(
        vec![used.clone(), dead],
        vec![call(&used, "src/b.rs", 1), call(&used, "tests/t.rs", 1)],
    );
    let files = audited(&["src/a.rs"]);
    let d = dead_code(&w, &files);
    assert!(
        d.contains("Of 2 audited function(s) outside test files, 1 have no caller"),
        "{d}"
    );
    assert!(d.contains("- `dead` — src/a.rs:9"), "{d}");
    assert!(!d.contains("GAPS"), "{d}");
    let h = test_health(&w, &files);
    assert!(
        h.contains("1 have a caller in a test file and 1 have none"),
        "{h}"
    );
    assert!(h.contains("`src`: 1 function(s) no test file calls"), "{h}");
    w.unindexed = vec!["gen/".into()];
    if let Ok(c) = w.calls.as_mut() {
        c.unreadable = 2;
    }
    if let Ok(d) = w.defined.as_mut() {
        d.cut = true;
    }
    let gaps = dead_code(&w, &files);
    assert!(
        gaps.starts_with("GAPS: the graph's answers were cut at 40000 rows"),
        "{gaps}"
    );
    assert!(gaps.contains("2 of its rows did not read"), "{gaps}");
    assert!(
        gaps.contains(
            "its index left out 1 file(s) or directories — their calls are not in the graph: gen/"
        ),
        "{gaps}"
    );
    w.defined = Err("no functions".into());
    assert_eq!(
        test_health(&w, &files),
        "The graph's functions could not be read: no functions.\n"
    );
}

#[test]
fn cut_calls_give_dead_code_and_test_health_no_candidates_and_no_counts_only_the_cut() {
    let (used, dead) = (def("used", "src/a.rs", 1), def("dead", "src/a.rs", 9));
    let mut w = whole(vec![used.clone(), dead], vec![call(&used, "src/b.rs", 1)]);
    if let Ok(c) = w.calls.as_mut() {
        c.cut = true;
    }
    let files = audited(&["src/a.rs"]);
    for (name, t) in [
        ("dead code", dead_code(&w, &files)),
        ("test health", test_health(&w, &files)),
    ] {
        assert!(
            !t.contains("`dead`") && !t.contains("`used`"),
            "{name}: {t}"
        );
        assert!(
            !t.contains("Of ") && !t.contains("have none"),
            "{name}: {t}"
        );
        assert!(t.contains("calls were cut at 40000 rows"), "{name}: {t}");
        assert!(t.contains("build your own picture"), "{name}: {t}");
    }
    let arch = text(&w, &files);
    assert!(
        arch.starts_with("GAPS: the graph's answers were cut"),
        "{arch}"
    );
}

#[test]
fn a_list_past_its_bound_says_how_many_it_left_out() {
    let items: Vec<String> = (0..5).map(|i| i.to_string()).collect();
    assert_eq!(
        listed(&items, 2),
        "- 0\n- 1\n- … and 3 more not listed here\n"
    );
    assert_eq!(listed(&items[..2], 2), "- 0\n- 1\n");
}

#[test]
fn a_long_cycle_names_its_first_directories_and_how_many_more_its_weakest_edges_its_own() {
    let n = 14;
    let dirs: Vec<String> = (0..n).map(|i| format!("d{i:02}")).collect();
    let mut e: super::architecture::Edges = (0..n)
        .map(|i| ((dirs[i].clone(), dirs[(i + 1) % n].clone()), 5))
        .collect();
    e.insert(("d00".into(), "out".into()), 1);
    let cycles = cycles(&e);
    assert_eq!(cycles.len(), 1);
    let calls: Vec<Call> = e
        .iter()
        .map(|((a, b), c)| call(&def("f", &format!("{b}/f.rs"), 1), &format!("{a}/c.rs"), *c))
        .collect();
    let files: Vec<String> = e
        .keys()
        .flat_map(|(a, b)| [format!("{a}/c.rs"), format!("{b}/f.rs")])
        .collect();
    let audited: Audited = files.into_iter().collect();
    let t = text(&whole(vec![], calls), &audited);
    assert!(t.contains("14 directories: `d00`,"), "{t}");
    assert!(t.contains("`d11` and 2 more;"), "{t}");
    assert!(
        !t.contains("weakest edges: `d00` → `out`"),
        "an edge leaving the cycle is not its own: {t}"
    );
    let twelve: super::architecture::Edges = (0..12)
        .map(|i| ((dirs[i].clone(), dirs[(i + 1) % 12].clone()), 5))
        .collect();
    let calls: Vec<Call> = twelve
        .keys()
        .map(|(a, b)| call(&def("f", &format!("{b}/f.rs"), 1), &format!("{a}/c.rs"), 5))
        .collect();
    let all: Audited = twelve
        .keys()
        .flat_map(|(a, b)| [format!("{a}/c.rs"), format!("{b}/f.rs")])
        .collect();
    let t = text(&whole(vec![], calls), &all);
    assert!(
        t.contains("`d11`; its weakest"),
        "twelve named whole, none more: {t}"
    );
}

#[test]
fn the_count_of_judged_functions_leaves_out_main_test_files_and_unaudited_files() {
    let used = def("used", "src/a.rs", 1);
    let w = whole(
        vec![
            used.clone(),
            def("main", "src/a.rs", 5),
            def("t", "tests/t.rs", 1),
            def("v", "vendor/v.rs", 1),
        ],
        vec![call(&used, "src/b.rs", 1)],
    );
    let d = dead_code(&w, &audited(&["src/a.rs", "tests/t.rs"]));
    assert!(
        d.contains("Of 1 audited function(s) outside test files, 0 have no caller"),
        "{d}"
    );
}
