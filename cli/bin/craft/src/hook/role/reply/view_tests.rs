use serde_json::json;

use super::{read, route, sha};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const H: &str = "cccccccccccccccccccccccccccccccccccccccc";

#[test]
fn the_author_s_own_reviews_are_left_out_and_the_others_kept() {
    let answer = json!({"url": "https://github.com/o/r/pull/7", "headRefOid": H,
    "author": {"login": "me"},
    "reviews": [
        {"author": {"login": "bot"}, "commit": {"oid": A}},
        {"author": {"login": "me"}, "commit": {"oid": H}},
        {"author": {"login": "you"}, "commit": {"oid": B}},
        {"author": {"login": "you"}},
    ]});
    let (url, head, reviewed) = read(answer.to_string().as_bytes()).unwrap();
    assert_eq!(
        (url.as_str(), head.as_str()),
        ("https://github.com/o/r/pull/7", H)
    );
    assert_eq!(reviewed, [A, B]);
    let no_author = json!({"url": "u", "headRefOid": H, "reviews": [{"commit": {"oid": A}}]});
    assert_eq!(read(no_author.to_string().as_bytes()).unwrap().2, [A]);
}

#[test]
fn an_answer_with_no_readable_head_is_refused() {
    let bad = json!({"url": "u", "headRefOid": "--upload-pack=x", "reviews": []});
    assert!(
        read(bad.to_string().as_bytes())
            .unwrap_err()
            .contains("--upload-pack")
    );
    assert!(read(b"not json").unwrap_err().contains("no PR"));
}

#[test]
fn only_a_full_commit_name_is_a_sha() {
    assert!(sha(A));
    assert!(sha(&"0123456789abcdefABCD".repeat(2)));
    for s in [
        "",
        "abc1234",
        A.get(..39).unwrap(),
        &format!("{A}0"),
        &"g".repeat(40),
    ] {
        assert!(!sha(s), "{s}");
    }
}

#[test]
fn a_pr_url_is_its_review_comments_route() {
    assert_eq!(
        route("https://github.com/o/r/pull/7"),
        Some(("github.com", "repos/o/r/pulls/7".to_owned()))
    );
    assert_eq!(
        route("https://ghe.io/o/r/pull/12"),
        Some(("ghe.io", "repos/o/r/pulls/12".to_owned()))
    );
    for url in [
        "http://github.com/o/r/pull/7",
        "https://github.com/o/r/issues/7",
        "https://github.com/o/r/pull/7x",
        "https://github.com/o/r/pull/",
        "https://github.com/-o/r/pull/7",
        "https://github.com/o//pull/7",
        "https://github.com/o/r",
    ] {
        assert_eq!(route(url), None, "{url}");
    }
}
