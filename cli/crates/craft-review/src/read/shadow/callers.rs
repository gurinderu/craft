//! The callers of the changed symbols a narrowing round may trust: the consumers list's, only when
//! the code graph built it and nothing cut it short — a symbol past the limit, a question not
//! asked or failed, callers cut at a cap, a caller file unread, a name not searched, a line no item
//! held, or the list's own failure — and only when every file the fix commits changed is Rust code
//! the list reads symbols from: it reads no test file and no other language, so the callers of
//! what changed there are named by nothing. A list missing callers would let one be skipped.

use std::collections::BTreeSet;

use crate::consumers::{Consumers, GRAPH};

/// The files of the callers in `c` of the changes to `delta`, when the code graph built it whole
/// over Rust code alone; `None` otherwise.
#[must_use]
pub fn of(c: &Consumers, delta: &[String]) -> Option<BTreeSet<String>> {
    let listed = |f: &String| f.ends_with(".rs") && !crate::paths::is_test_path(f);
    let graph = c.sources.iter().any(|s| s == GRAPH) && delta.iter().all(listed);
    let cut = !c.failed.is_empty()
        || !c.unlisted.is_empty()
        || !c.graph_unasked.is_empty()
        || !c.graph_truncated.is_empty()
        || !c.graph_unreadable.is_empty()
        || !c.unsearched.is_empty()
        || !c.unplaced.is_empty()
        || !c.unreadable.is_empty()
        || c.graph_unlocated > 0
        || c.capped > 0;
    (graph && !cut).then(|| {
        c.symbols
            .iter()
            .flat_map(|s| s.sites.iter().map(|x| x.file.clone()))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::of;
    use crate::consumers::Consumers;

    fn list(extra: &serde_json::Value) -> Consumers {
        let mut v = json!({"sources": [crate::consumers::GRAPH],
            "symbols": [{"name": "f", "file": "c.rs", "line": 1,
                         "sites": [{"file": "b.rs", "line": 3, "text": "f()", "from": []}]}]});
        if let (Some(o), Some(x)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(x.clone());
        }
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_whole_graph_list_names_its_caller_files_and_any_cut_names_none() {
        let delta = vec!["src/c.rs".to_owned()];
        assert_eq!(
            of(&list(&json!({})), &delta)
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            ["b.rs"]
        );
        assert!(
            of(&list(&json!({"sources": ["name search"]})), &delta).is_none(),
            "no graph"
        );
        for cut in [
            json!({"failed": "x"}),
            json!({"unlisted": ["g (d.rs)"]}),
            json!({"graphUnasked": ["g (time)"]}),
            json!({"graphTruncated": ["g"]}),
            json!({"graphUnreadable": ["d.rs (gone)"]}),
            json!({"unsearched": ["new"]}),
            json!({"unplaced": ["d.rs:1"]}),
            json!({"unreadable": ["d.rs (x)"]}),
            json!({"graphUnlocated": 1}),
            json!({"capped": 2}),
        ] {
            assert!(of(&list(&cut), &delta).is_none(), "{cut}");
        }
        // A change the list reads no symbols from: a test, or another language.
        for file in ["tests/common/mod.rs", "src/lib_tests.rs", "content/x.json"] {
            let delta = vec!["c.rs".to_owned(), file.to_owned()];
            assert!(of(&list(&json!({})), &delta).is_none(), "{file}");
        }
    }
}
