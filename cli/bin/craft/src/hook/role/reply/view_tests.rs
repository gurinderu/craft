use serde_json::json;

use super::{commented, read, route, sha};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const H: &str = "cccccccccccccccccccccccccccccccccccccccc";

#[test]
fn the_author_s_own_reviews_are_left_out_and_the_others_kept() {
    let answer = json!({"url": "https://github.com/o/r/pull/7", "headRefOid": H,
    "baseRefName": "main", "author": {"login": "me"},
    "reviews": [
        {"author": {"login": "bot"}, "commit": {"oid": A}},
        {"author": {"login": "me"}, "commit": {"oid": H}},
        {"author": {"login": "you"}, "commit": {"oid": B}},
        {"author": {"login": "you"}},
    ]});
    let (pr, author) = read(answer.to_string().as_bytes()).unwrap();
    assert_eq!(
        (pr.url.as_str(), pr.head.as_str(), pr.base.as_deref()),
        ("https://github.com/o/r/pull/7", H, Some("main"))
    );
    assert_eq!(pr.reviewed, [A, B]);
    assert_eq!(author.as_deref(), Some("me"));
    let no_author = json!({"url": "u", "headRefOid": H, "baseRefName": "",
        "reviews": [{"commit": {"oid": A}}]});
    let (pr, author) = read(no_author.to_string().as_bytes()).unwrap();
    assert_eq!(
        (pr.reviewed, pr.base, author),
        (vec![A.to_owned()], None, None)
    );
}

#[test]
fn the_author_s_own_review_comments_are_left_out() {
    let listed = format!("me\t{H}\nyou\t{A}\n\t{B}\n");
    assert_eq!(commented(listed.as_bytes(), Some("me")), [A, B]);
    assert_eq!(commented(listed.as_bytes(), None), [H, A, B]);
    assert_eq!(commented(format!("{A}\n").as_bytes(), Some("me")), [A]);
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
