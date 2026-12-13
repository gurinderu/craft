//! The callers of the changed symbols a narrowing round may trust: the consumers list's, only when
//! the code graph built it and nothing cut it short — a symbol past the limit, a question not
//! asked or failed, callers cut at a cap, a caller file unread, a name not searched, a line no item
//! held, or the list's own failure. A list missing callers would let one of them be skipped.

use std::collections::BTreeSet;

use crate::consumers::{Consumers, GRAPH};

/// The files of the callers in `c`, when the code graph built it whole; `None` otherwise.
#[must_use]
pub fn of(c: &Consumers) -> Option<BTreeSet<String>> {
    let graph = c.sources.iter().any(|s| s == GRAPH);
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
        assert_eq!(
            of(&list(&json!({})))
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            ["b.rs"]
        );
        assert!(
            of(&list(&json!({"sources": ["name search"]}))).is_none(),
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
            assert!(of(&list(&cut)).is_none(), "{cut}");
        }
    }
}
