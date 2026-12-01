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
            "gh api --silent repos/o/r/pulls/7/reviews -f event=COMMENT",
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
fn a_waiver_counts_only_in_front_of_the_gh_call_or_exported_before_it() {
    let waived = |c: &str| recognize(c).is_some_and(|p| p.waived);
    assert!(waived("env CRAFT_REREVIEW_WAIVED=1 gh pr comment 7 -b ok"));
    assert!(waived(
        "export CRAFT_REREVIEW_WAIVED=1 && cd x && gh pr comment 7 -b ok"
    ));
    for command in [
        "gh pr comment 7 -b CRAFT_REREVIEW_WAIVED=1",
        "gh pr comment 7 -F - <<'EOF'\nCRAFT_REREVIEW_WAIVED=1\nEOF",
        "echo CRAFT_REREVIEW_WAIVED=1; gh pr comment 7 -b ok",
        "gh pr comment 7 -b ok; export CRAFT_REREVIEW_WAIVED=1",
        "gh pr comment 7 -b ok && CRAFT_REREVIEW_WAIVED=1 true",
        "CRAFT_REREVIEW_WAIVED=1; gh pr comment 7 -b ok",
    ] {
        assert!(recognize(command).is_some(), "{command}");
        assert!(!waived(command), "{command}");
    }
}

#[test]
fn redirections_and_here_documents_are_no_selector() {
    for (command, selector) in [
        ("gh pr comment -F - <<'EOF'\nfixed in abc\nEOF", None),
        (
            "gh pr comment -F - <<-EOF\n\tgh pr comment 9\n\tEOF\n",
            None,
        ),
        ("gh pr review --comment -b x 2>&1", None),
        ("gh pr comment -b x >/tmp/out 2>/dev/null", None),
        ("gh pr comment -F - < body.md", None),
        ("gh pr comment -F - <<< 'fixed'", None),
        ("gh pr comment -b x &> log", None),
        ("gh pr comment -b x 2>&1 | tee log", None),
        ("gh pr comment -b x >| log 7", Some("7")),
        ("gh pr comment <<EOF 7 -F -\nbody\nEOF", Some("7")),
    ] {
        assert_eq!(hit(command), target(selector, None), "{command}");
    }
}

#[test]
fn a_here_document_s_body_and_a_shell_comment_publish_nothing() {
    for command in [
        "cat > notes.md <<'EOF'\ngh pr comment 7 -b fixed\nEOF",
        "cat <<EOF | wc -l\nthen gh api repos/o/r/pulls/7/comments -f body=x\nEOF\n",
        "# later: gh pr comment 7\ngit push",
        "git push # then gh pr comment 7 -b fixed",
        "echo gh pr comment 7",
        "printf '%s' x | xargs echo gh pr review 7 --approve",
    ] {
        assert_eq!(recognize(command), None, "{command}");
    }
    let after = hit("cat <<EOF > b.md\ngh pr comment 1\nEOF\ngh pr comment 7 -F b.md");
    assert_eq!(after, target(Some("7"), None));
    let hash = hit("gh pr comment 7 -b 'see #3' # a note");
    assert_eq!(hash, target(Some("7"), None));
}

#[test]
fn a_later_simple_command_is_read_too_and_quotes_do_not_cut_it() {
    let t = hit("git push && gh api repos/o/r/pulls/8/comments -f 'body=a && b' | cat");
    assert_eq!(t, target(Some("8"), Some("o/r")));
    let t = hit("x=\"a \\\"q\\\" b\" gh pr comment 4 -b \"$x\"\n");
    assert_eq!(t.selector.as_deref(), Some("4"));
}

#[test]
fn only_a_shell_variable_s_assignment_stands_in_front_of_gh() {
    for command in ["_X=1 gh pr comment 7", "A_1=x env gh pr comment 7"] {
        assert_eq!(hit(command), target(Some("7"), None), "{command}");
    }
    for command in [
        "1X=2 gh pr comment 7",
        "-X=1 gh pr comment 7",
        "A-B=1 gh pr comment 7",
    ] {
        assert_eq!(recognize(command), None, "{command}: the command is not gh");
    }
}

#[test]
fn a_reserved_word_puts_the_next_word_in_command_position() {
    for command in [
        "for n in 7; do gh pr comment 7 -b ok; done",
        "if gh pr comment 7 -b ok; then echo y; fi",
        "if true; then gh pr comment 7 -b ok; fi",
        "if false; then :; else gh pr comment 7 -b ok; fi",
        "if false; then :; elif gh pr comment 7 -b ok; then :; fi",
        "{ gh pr comment 7 -b ok; }",
        "! gh pr comment 7 -b ok",
        "while gh pr review 7 --approve; do :; done",
        "until gh pr review 7 --approve; do :; done",
        "while true; do gh pr review 7 --approve; done",
        "! CRAFT_X=1 gh pr comment 7 -b ok",
    ] {
        assert_eq!(hit(command), target(Some("7"), None), "{command}");
    }
    let waived = recognize("if true; then CRAFT_REREVIEW_WAIVED=1 gh pr comment 7; fi");
    assert!(waived.is_some_and(|p| p.waived));
}

#[test]
fn a_wrapper_s_options_and_their_values_stand_between_it_and_gh() {
    for command in [
        "env -i gh pr comment 7 -b ok",
        "env -u X gh pr comment 7 -b ok",
        "time -p gh pr comment 7 -b ok",
        "exec -a n gh pr comment 7 -b ok",
        "command -p gh pr comment 7 -b ok",
        "timeout 30 gh pr comment 7 -b ok",
        "timeout -s KILL 30 gh pr comment 7 -b ok",
        "timeout 1.5s gh pr comment 7 -b ok",
        "nice gh pr comment 7 -b ok",
        "nice -n 5 gh pr comment 7 -b ok",
        "ionice -c 2 gh pr comment 7 -b ok",
        "sudo gh pr comment 7 -b ok",
        "sudo -u x gh pr comment 7 -b ok",
        "doas -u x gh pr comment 7 -b ok",
        "stdbuf -o0 gh pr comment 7 -b ok",
        "nohup gh pr comment 7 -b ok",
        "xargs gh pr comment 7 -b",
        "sudo -E env A=1 timeout 9 /usr/bin/gh pr comment 7 -b ok",
    ] {
        assert_eq!(hit(command), target(Some("7"), None), "{command}");
    }
    let waived = recognize("sudo env CRAFT_REREVIEW_WAIVED=1 gh pr comment 7 -b ok");
    assert!(waived.is_some_and(|p| p.waived));
}

#[test]
fn gh_as_an_argument_of_another_command_is_still_none() {
    for command in [
        "echo gh pr comment 7",
        "git commit -m \"gh pr comment\"",
        "xargs echo gh pr comment 7",
        "sudo -u x echo gh pr comment 7",
        "timeout 30 echo gh pr comment 7",
        "sudo --preserve-env=A echo gh pr comment 7",
        "if echo gh pr comment 7; then :; fi",
        "do_it gh pr comment 7",
    ] {
        assert_eq!(recognize(command), None, "{command}");
    }
}

#[test]
fn a_subshell_in_a_command_substitution_is_read() {
    let t = hit("out=$((cd r && gh pr comment 7 -b x) 2>&1)");
    assert_eq!(t, target(Some("7"), None));
}

#[test]
fn an_arithmetic_shift_is_read_as_a_here_document_a_known_miss() {
    // Fails open: `$((` is never read as arithmetic, so its `<<` hides the next line.
    assert_eq!(recognize("x=$((1<<2))\ngh pr comment 7 -b ok"), None);
}
