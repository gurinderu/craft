use super::{Publish, Target, recognize};

fn target(selector: Option<&str>, repo: Option<&str>) -> Target {
    Target {
        selector: selector.map(str::to_owned),
        repo: repo.map(str::to_owned),
        host: None,
    }
}

fn hit(command: &str) -> Target {
    let Some(Publish { target, waived }) = recognize(command) else {
        panic!("{command}: a publication missed");
    };
    assert!(!waived, "{command}");
    target
}

#[test]
fn gh_pr_comment_and_review_are_publications_with_their_pr() {
    for (command, selector, repo) in [
        ("gh pr comment 12 --body 'fixed in abc'", Some("12"), None),
        ("gh pr comment --body \"done; see #3\" 12", Some("12"), None),
        ("gh pr review -R o/r 7 --approve", Some("7"), Some("o/r")),
        ("gh pr review --repo=o/r --comment -b ok", None, Some("o/r")),
        (
            "cd x && /usr/bin/gh pr comment https://github.com/o/r/pull/9 -F -",
            Some("https://github.com/o/r/pull/9"),
            None,
        ),
        (
            "rtk gh pr comment --body-file /tmp/b feat/x",
            Some("feat/x"),
            None,
        ),
        ("gh pr comment -- 5", Some("5"), None),
        ("gh pr comment -R=o/r 5 -b x", Some("5"), Some("o/r")),
        ("gh pr review -Ro/r --approve 5", Some("5"), Some("o/r")),
        ("gh pr comment \\\n  5 --body x", Some("5"), None),
    ] {
        assert_eq!(hit(command), target(selector, repo), "{command}");
    }
}

#[test]
fn gh_api_posts_to_a_pr_s_reviews_and_comments_are_publications() {
    for (command, repo) in [
        (
            "gh api repos/o/r/pulls/7/comments/123/replies -f body=fixed",
            Some("o/r"),
        ),
        (
            "gh api -X POST /repos/o/r/pulls/7/comments --input c.json",
            Some("o/r"),
        ),
        (
            "gh api --method=post repos/o/r/pulls/7/reviews",
            Some("o/r"),
        ),
        (
            "gh api -XPOST repos/o/r/pulls/7/reviews/9/events",
            Some("o/r"),
        ),
        (
            "gh api repos/o/r/issues/7/comments -F body=@b.md",
            Some("o/r"),
        ),
        (
            "gh api 'repos/{owner}/{repo}/pulls/7/comments' -fbody=x",
            None,
        ),
        ("gh api repos/{owner}/r/pulls/7/comments -f body=x", None),
        ("gh api repos/o/{repo}/pulls/7/comments -f body=x", None),
        (
            "gh api --silent -i repos/o/r/pulls/7/reviews -f event=COMMENT",
            Some("o/r"),
        ),
        ("gh api -X=POST repos/o/r/issues/7/comments", Some("o/r")),
        (
            "gh api https://api.github.com/repos/o/r/issues/7/comments?x=1 --raw-field body=y",
            Some("o/r"),
        ),
    ] {
        assert_eq!(hit(command), target(Some("7"), repo), "{command}");
    }
    let enterprise = hit("gh api --hostname ghe.io repos/o/r/pulls/7/reviews -f event=COMMENT");
    assert_eq!(enterprise.host.as_deref(), Some("ghe.io"));
}

#[test]
fn reads_edits_other_routes_and_craft_s_own_post_are_not_publications() {
    for command in [
        "gh api repos/o/r/pulls/7/comments",
        "gh api --paginate repos/o/r/pulls/7/reviews --jq '.[].body'",
        "gh api -X GET repos/o/r/pulls/7/comments -f per_page=100",
        "gh api --method GET repos/o/r/pulls/7/reviews --input q.json",
        "gh api repos/o/r/pulls//comments -f body=x",
        "gh api -X PATCH repos/o/r/pulls/comments/5 -f body=x",
        "gh api repos/o/r/pulls/7/requested_reviewers -f reviewers[]=a",
        "gh api repos/o/r/issues/7/labels -f labels[]=bug",
        "gh api repos/o/r/pulls/x/comments -f body=x",
        "gh api graphql -f query='mutation { addPullRequestReview }'",
        "gh pr view 7 --comments",
        "gh pr create --body 'gh pr comment'",
        "git commit -m 'gh pr comment 7'",
        "craft review post 3 --pr 7",
        "sh integrations/shared/craft-cli.sh review post 2",
        "echo gh",
        "",
    ] {
        assert_eq!(recognize(command), None, "{command}");
    }
}

#[test]
fn the_waiver_is_a_word_of_the_command_not_a_word_inside_a_body() {
    let waived = |c: &str| recognize(c).is_some_and(|p| p.waived);
    assert!(waived("CRAFT_REREVIEW_WAIVED=1 gh pr comment 7 -b ok"));
    assert!(waived(
        "export CRAFT_REREVIEW_WAIVED=1; gh pr review 7 --approve"
    ));
    assert!(!waived(
        "gh pr comment 7 -b 'set CRAFT_REREVIEW_WAIVED=1 next time'"
    ));
    assert!(!waived("CRAFT_REREVIEW_WAIVED=0 gh pr comment 7 -b ok"));
}

#[test]
fn a_later_simple_command_is_read_too_and_quotes_do_not_cut_it() {
    let t = hit("git push && gh api repos/o/r/pulls/8/comments -f 'body=a && b' | cat");
    assert_eq!(t, target(Some("8"), Some("o/r")));
    let t = hit("x=\"a \\\"q\\\" b\" gh pr comment 4 -b \"$x\"\n");
    assert_eq!(t.selector.as_deref(), Some("4"));
}
