//! The tests' GitHub answers and run records, written as JSON and read as the command reads gh's.

use craft_store::js::{Js, Obj};
use serde_json::{Value, json};

use super::github::{Comment, PrView};
use super::patterns::Patterns;

pub fn patterns() -> Patterns {
    Patterns::new().unwrap()
}

/// A commit id of one digit repeated.
pub fn sha(i: u32) -> String {
    i.to_string().repeat(40).chars().take(40).collect()
}

pub fn obj(v: &Value) -> Obj {
    match Js::from(v) {
        Js::Obj(o) => o,
        other @ (Js::Null | Js::Bool(_) | Js::Num(_) | Js::Str(_) | Js::Arr(_)) => {
            panic!("not an object: {other:?}")
        }
    }
}

/// `{ ...base, ...over }` of two JSON objects.
pub fn merged(mut base: Value, over: &Value) -> Value {
    if let (Some(b), Some(o)) = (base.as_object_mut(), over.as_object()) {
        for (k, v) in o {
            b.insert(k.clone(), v.clone());
        }
    }
    base
}

/// An inline comment of the external reviewer on `src/a.rs:40` at the first commit, as `over` changes it.
pub fn comment_json(id: u64, body: &str, over: &Value) -> Value {
    let base = json!({
        "id": id,
        "user": { "login": "ext-reviewer" },
        "body": body,
        "path": "src/a.rs",
        "line": 40,
        "original_commit_id": sha(1),
        "created_at": "2026-10-01T10:00:00Z",
        "html_url": format!("https://github.com/example/repo/pull/7#discussion_r{id}"),
    });
    merged(base, over)
}

pub fn comment(id: u64, body: &str, over: &Value) -> Comment {
    Comment::read(&obj(&comment_json(id, body, over)))
}

pub fn review(body: &str, at: &str, over: &Value) -> Value {
    let base = json!({ "author": { "login": "ext-reviewer" }, "body": body, "submittedAt": at, "commit": { "oid": sha(1) } });
    merged(base, over)
}

pub fn pr_json(reviews: &[Value]) -> Value {
    json!({
        "author": { "login": "pr-author" },
        "headRefName": "feat/x",
        "commits": [{ "oid": sha(1) }, { "oid": sha(2) }],
        "reviews": reviews,
    })
}

pub fn pr(reviews: &[Value]) -> PrView {
    PrView::read(&obj(&pr_json(reviews)))
}

pub fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}
