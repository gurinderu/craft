use serde_json::{Value, json};

use super::*;

fn f(sev: &str, source: &str, title: &str, line: u32) -> Value {
    json!({"severity": sev, "title": title, "file": "src/a.rs", "line": line, "why": "w", "source": source,
           "ruleId": "", "whereChecked": "", "foundInRound": line % 2 + 1, "profile": "rust",
           "foundBy": "lens", "lensRound": line % 2 + 1})
}

#[test]
fn a_rule_flood_is_rolled_up_past_three_worst_first() {
    let p = Profile::rust().unwrap();
    let mut pool: Vec<Value> = (1..=5)
        .map(|i| {
            let mut x = f(
                if i == 5 { "Medium" } else { "Low" },
                "api-idioms",
                &format!("t{i}"),
                i,
            );
            x["ruleId"] = json!("API-001");
            x
        })
        .collect();
    pool.push(f("High", "errors", "keep", 9));
    let out = prepare(&pool, std::slice::from_ref(&p), &|_| String::new()).0;
    assert_eq!(out.len(), 5);
    assert_eq!(out[0]["title"], "keep", "the rest first, in order");
    assert_eq!(out[1]["title"], "t5", "the worst instance leads its group");
    assert_eq!(out[4]["title"], "t3 — and 1 more of the same (API-001)");
    assert!(
        out[4]["why"]
            .as_str()
            .unwrap()
            .contains("Repeated 2 more times across the diff (src/a.rs:3, src/a.rs:4)")
    );
    assert_eq!(
        out[4]["foundInRound"], 1,
        "the earliest round of what it folds"
    );
    assert_eq!(
        out[4]["foundInRounds"],
        json!([1, 2]),
        "every round it folds"
    );
}

#[test]
fn same_spot_and_model_groups_merge_as_one_component() {
    let pool = vec![
        f("Medium", "errors", "the retry loop never stops", 3),
        f("High", "reconciler", "Retry loop never stops!", 3),
        f("Low", "tests", "no test pins the stop", 8),
        f("Low", "maintainability", "unrelated", 20),
    ];
    let (out, folded) = merge(&pool, Some(&json!({"groups": [[1, 2], [7, 1], [3]]})));
    assert_eq!(folded, 2);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0]["title"], "unrelated");
    let m = &out[1];
    assert_eq!(m["severity"], "High", "merged onto the worst member");
    assert_eq!(m["sources"], json!(["errors", "reconciler", "tests"]));
    assert!(
        m["why"]
            .as_str()
            .unwrap()
            .ends_with("(same defect also reported by: errors, tests)")
    );
    assert_eq!(m["foundInRound"], 1);
    assert_eq!(
        m["foundInRounds"],
        json!([1, 2]),
        "the rounds its members were raised in"
    );
    let (same, n) = merge(&pool, None);
    assert_eq!(
        (same.len(), n),
        (3, 1),
        "without the model only the same-spot pair merges"
    );
}

/// What folds into what, and how many: each member's key to the key of the worst member it was
/// merged onto, the count the pool fell by.
#[test]
fn each_folded_finding_is_keyed_to_the_one_it_was_merged_onto() {
    let pool = vec![
        f("Medium", "errors", "the retry loop never stops", 3),
        f("High", "reconciler", "Retry loop never stops!", 3),
        f("Low", "tests", "no test pins the stop", 8),
        f("Low", "a", "one", 20),
        f("Low", "b", "two", 21),
        f("Low", "c", "three", 22),
    ];
    let groups = json!({"groups": [[1, 2]]});
    let (out, folded) = merge(&pool, Some(&groups));
    assert_eq!((out.len(), folded), (4, 2));
    let key = |v: &Value| format!("{}:{}", v["line"], v["title"].as_str().unwrap());
    let mut keys = folded_keys(&pool, Some(&groups), &key);
    keys.sort();
    let onto = "3:Retry loop never stops!".to_owned();
    assert_eq!(
        keys,
        [
            ("3:the retry loop never stops".to_owned(), onto.clone()),
            ("8:no test pins the stop".to_owned(), onto)
        ]
    );
    assert!(
        folded_keys(&pool, None, &key).len() == 1,
        "the same-spot pair alone"
    );
}

/// Each finding a rule flood's roll-up folds is keyed to the one folding it; one kept as it is,
/// to none.
#[test]
fn each_rolled_up_finding_is_keyed_to_the_one_folding_it() {
    let p = Profile::rust().unwrap();
    let pool: Vec<Value> = (1..=5)
        .map(|i| {
            let mut x = f("Low", "api-idioms", &format!("t{i}"), i);
            x["ruleId"] = json!("API-001");
            x
        })
        .collect();
    let key = |v: &Value| v["title"].as_str().unwrap().to_owned();
    let (out, mut keys) = prepare(&pool, std::slice::from_ref(&p), &key);
    assert_eq!(out.len(), 4);
    keys.sort();
    let onto = "t4 — and 1 more of the same (API-001)".to_owned();
    assert_eq!(
        keys,
        [("t4".to_owned(), onto.clone()), ("t5".to_owned(), onto)]
    );
}
