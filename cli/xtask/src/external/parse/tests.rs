use regex::Regex;
use serde_json::{Value, json};

use super::{
    FINDING_COMMENT_MARKER, Options, Parsed, default_reviewers, detect_reviewer, parse_findings,
    status_replies,
};
use crate::external::fixtures::{comment, obj, patterns, pr, review, sha, strings};
use crate::external::github::{Comment, PrView};

mod formats;
mod rounds;

fn id_re() -> Regex {
    Regex::new("FR-[A-Z]+-[0-9a-f]{6}").unwrap()
}

/// The options a test changes; the rest as the default command line has them.
#[derive(Default, Clone, Copy)]
struct Knobs<'a> {
    ex: Option<&'a Regex>,
    fluence: bool,
    marked: bool,
    aside: bool,
}

/// Parses with the reviewers given, `id` pattern on or off, and the knobs.
fn parsed(pr: &PrView, comments: &[Comment], reviewers: &[&str], id: bool, k: Knobs<'_>) -> Parsed {
    let p = patterns();
    let (re, reviewers) = (id_re(), strings(reviewers));
    let sev_re = if k.fluence {
        &p.fluence_severity
    } else {
        &p.default_severity
    };
    let o = Options {
        reviewers: &reviewers,
        marked: if k.marked { &reviewers } else { &[] },
        id_re: id.then_some(&re),
        ex_re: k.ex,
        sev_re,
        marked_sev_re: sev_re,
        aside_pre_existing: k.aside,
    };
    parse_findings(&p, pr, comments, &o)
}

fn ids(p: &Parsed) -> Vec<&str> {
    p.findings.iter().map(|f| f.id.as_str()).collect()
}

fn none() -> Value {
    json!({})
}

#[test]
fn the_default_reviewers_are_every_commenter_and_reviewer_but_the_pr_author_and_ci_bots() {
    let comments = [
        comment(1, "x", &none()),
        comment(2, "y", &json!({ "user": { "login": "pr-author" } })),
        comment(
            3,
            "z",
            &json!({ "user": { "login": "github-actions[bot]" } }),
        ),
    ];
    let p = pr(&[
        review(
            "ok",
            "2026-10-01T10:00:00Z",
            &json!({ "author": { "login": "second-reviewer" } }),
        ),
        review(
            "",
            "2026-10-01T10:00:00Z",
            &json!({ "author": { "login": "ci" } }),
        ),
    ]);
    assert_eq!(
        default_reviewers(&patterns(), &p, &comments),
        ["ext-reviewer", "second-reviewer"]
    );
}

#[test]
fn status_replies_are_keyed_by_their_root_comment() {
    let reply = |id, body: &str, root: u64| comment(id, body, &json!({ "in_reply_to_id": root }));
    let comments = [
        reply(10, "Fixed at `2222222`", 1),
        reply(11, "Still present at `1111111` here", 1),
        reply(12, "thanks", 1),
        comment(
            13,
            "Fixed at `2222222`",
            &json!({ "in_reply_to_id": 2, "user": { "login": "pr-author" } }),
        ),
        reply(14, "Fixed at\n`abcdef1` after all", 3),
        reply(15, "Fixed in 9cc55d23.", 4),
        reply(16, "Still present at b743def687c0.\n\nThe gap remains.", 4),
    ];
    let r = status_replies(&patterns(), &comments, &strings(&["ext-reviewer"]), &[]);
    let key = |n: f64| n.to_bits();
    let of = |n: f64| {
        r[&key(n)]
            .iter()
            .map(|x| (x.status.as_str(), x.sha.as_str()))
            .collect::<Vec<_>>()
    };
    assert_eq!(r.len(), 3);
    assert_eq!(
        of(3.0),
        [("fixed", "abcdef1")],
        "the backticked form still reads past a newline"
    );
    assert_eq!(
        of(4.0),
        [("fixed", "9cc55d23"), ("still present", "b743def687c0")]
    );
    assert_eq!(
        of(1.0),
        [("fixed", "2222222"), ("still present", "1111111")]
    );
}

#[test]
fn a_number_in_a_reply_or_a_hex_word_not_right_after_its_status_is_no_sha() {
    let comments: Vec<Comment> = [
        "Not reproduced after 10000000 runs",
        "Fixed in 12345678.",
        "Fixed upstream, see deadbeef0 for the change",
        "Still present: the 1234567 run and abcdef1 too",
    ]
    .iter()
    .enumerate()
    .map(|(i, b)| comment(20 + i as u64, b, &json!({ "in_reply_to_id": 1 })))
    .collect();
    assert!(status_replies(&patterns(), &comments, &strings(&["ext-reviewer"]), &[]).is_empty());
}

#[test]
fn an_inline_finding_carries_its_id_severity_and_the_round_of_the_review_that_submitted_it() {
    let p = pr(&[
        review("later eligible review", "2026-10-01T11:00:00Z", &none()),
        review("round one", "2026-10-01T10:05:00Z", &none()),
        review("too early", "2026-10-01T09:00:00Z", &none()),
    ]);
    let got = parsed(
        &p,
        &[comment(
            1,
            "FR-RACE-abc123 should-fix\nthe lock is dropped",
            &none(),
        )],
        &["ext-reviewer"],
        true,
        Knobs::default(),
    );
    assert_eq!(got.unanchored, 0);
    let [f] = got.findings.as_slice() else {
        panic!("{:?}", got.findings)
    };
    assert_eq!(f.id, "FR-RACE-abc123");
    assert_eq!((f.path.as_deref(), f.line), (Some("src/a.rs"), Some(40.0)));
    assert_eq!(
        (f.sev.as_deref(), f.tier.as_deref()),
        (Some("should-fix"), Some("should-fix"))
    );
    assert_eq!(f.ctx, "FR-RACE-abc123 should-fix");
    assert_eq!(
        f.url.as_deref(),
        Some("https://github.com/example/repo/pull/7#discussion_r1")
    );
    assert_eq!(f.root_id, Some(1.0));
    assert_eq!(
        (f.round.at.as_str(), f.round.head.clone()),
        ("2026-10-01T10:05:00Z", Some(sha(1)))
    );
    assert_eq!(f.rounds, 1);
}

#[test]
fn with_an_id_pattern_a_root_without_one_is_counted_and_replies_are_never_findings() {
    let comments = [
        comment(1, "Fixed at `1111111`", &none()),
        comment(2, "FR-X-aaaaaa", &json!({ "in_reply_to_id": 1 })),
    ];
    let got = parsed(
        &pr(&[]),
        &comments,
        &["ext-reviewer"],
        true,
        Knobs::default(),
    );
    assert_eq!(
        (
            got.findings.len(),
            got.excluded,
            got.unanchored,
            got.pre_existing
        ),
        (0, 0, 1, 0)
    );
}

#[test]
fn only_a_nonempty_first_match_is_a_finding_id() {
    let p = patterns();
    let id = Regex::new(r"ID-\d+|\b").unwrap();
    let o = Options {
        reviewers: &strings(&["ext-reviewer"]),
        id_re: Some(&id),
        ex_re: None,
        sev_re: &p.default_severity,
        marked_sev_re: &p.default_severity,
        marked: &[],
        aside_pre_existing: false,
    };
    let roots = [
        comment(1, "note ID-1", &none()),
        comment(2, "ID-2", &none()),
    ];
    let inline = parse_findings(&p, &pr(&[]), &roots, &o);
    assert_eq!(inline.unanchored, 1);
    assert_eq!(ids(&inline), ["ID-2"]);

    let body = "- **note ID-3**\n- **ID-4**";
    let view = pr(&[review(body, "2026-10-01T10:05:00Z", &none())]);
    let bullets = parse_findings(&p, &view, &[], &o);
    assert_eq!(ids(&bullets), ["ID-4"]);
    assert_eq!(bullets.unanchored, 0);
}

#[test]
fn a_finding_raised_again_keeps_its_earliest_round_and_counts_the_rounds() {
    let later = comment(
        2,
        "FR-RACE-abc123 again",
        &json!({ "created_at": "2026-10-03T10:00:00Z", "original_commit_id": sha(2) }),
    );
    let got = parsed(
        &pr(&[]),
        &[later, comment(1, "FR-RACE-abc123 first", &none())],
        &["ext-reviewer"],
        true,
        Knobs::default(),
    );
    assert_eq!(got.findings[0].rounds, 2);
    assert_eq!(got.findings[0].round.head, Some(sha(1)));
    assert_eq!(got.findings[0].round.at, "2026-10-01T10:00:00Z");
}

#[test]
fn review_body_bullets_with_an_id_add_findings_with_their_headings_severity() {
    let body = "## Must fix\n- **FR-WIRE-111111** stored range `src/b.rs:12` fails\n- plain bullet\n### Optional\n- **FR-NIT-222222** naming\n- **FR-RACE-abc123** dup of inline";
    let p = pr(&[review(body, "2026-10-02T00:00:00Z", &none())]);
    let got = parsed(
        &p,
        &[comment(1, "FR-RACE-abc123 inline", &none())],
        &["ext-reviewer"],
        true,
        Knobs::default(),
    );
    let by = |id: &str| got.findings.iter().find(|f| f.id == id).unwrap();
    let mut all = ids(&got);
    all.sort_unstable();
    assert_eq!(all, ["FR-NIT-222222", "FR-RACE-abc123", "FR-WIRE-111111"]);
    let wire = by("FR-WIRE-111111");
    assert_eq!(
        (wire.path.as_deref(), wire.line, wire.sev.as_deref()),
        (Some("src/b.rs"), Some(12.0), Some("must-fix"))
    );
    assert_eq!(
        wire.ctx,
        "Must fix - **FR-WIRE-111111** stored range `src/b.rs:12` fails"
    );
    assert_eq!(by("FR-NIT-222222").sev.as_deref(), Some("optional"));
    assert_eq!(
        by("FR-RACE-abc123").root_id,
        Some(1.0),
        "the inline comment wins over the bullet"
    );
}

#[test]
fn the_exclude_pattern_drops_a_finding_by_its_first_line_with_every_comment_under_its_id() {
    let comments = [
        comment(1, "FR-DOC-333333 docs typo", &none()),
        comment(
            2,
            "FR-DOC-333333 still here",
            &json!({ "created_at": "2026-10-02T00:00:00Z" }),
        ),
        comment(3, "FR-RACE-abc123 race\nnot just a typo", &none()),
    ];
    let ex = Regex::new("(?i)typo").unwrap();
    let got = parsed(
        &pr(&[]),
        &comments,
        &["ext-reviewer"],
        true,
        Knobs {
            ex: Some(&ex),
            ..Knobs::default()
        },
    );
    assert_eq!(ids(&got), ["FR-RACE-abc123"]);
    assert_eq!(got.excluded, 1);
}

#[test]
fn without_an_id_pattern_each_root_comment_is_keyed_by_its_github_id() {
    let comments = [
        comment(1, "a\nb", &none()),
        comment(2, "a\nb", &json!({ "line": 55 })),
        comment(3, "other", &none()),
    ];
    assert_eq!(
        ids(&parsed(
            &pr(&[]),
            &comments,
            &["ext-reviewer"],
            false,
            Knobs::default()
        )),
        ["r1", "r2", "r3"]
    );
}

#[test]
fn the_marker_is_the_one_the_craft_binary_posts() {
    let rust = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../crates/craft-review/src/publish/body.rs"
    ))
    .unwrap();
    let re = Regex::new(r#"pub\(crate\) const MARKER: &str = "([^"]+)";"#).unwrap();
    assert_eq!(
        re.captures(&rust).unwrap().get(1).unwrap().as_str(),
        FINDING_COMMENT_MARKER
    );
}

#[test]
fn a_post_carrying_crafts_finding_marker_is_never_the_external_reviewers() {
    let craft = format!("[High] lock dropped\n{FINDING_COMMENT_MARKER}");
    let comments = [
        comment(1, &craft, &json!({ "user": { "login": "craft-poster" } })),
        comment(2, &format!("FR-RACE-abc123 {craft}"), &none()),
        comment(3, "FR-RACE-def456 race", &none()),
    ];
    let body = format!("## Must fix\n- **FR-WIRE-111111** x {FINDING_COMMENT_MARKER}");
    let p = pr(&[review(
        &body,
        "2026-10-02T00:00:00Z",
        &json!({ "author": { "login": "craft-poster" } }),
    )]);
    assert_eq!(
        default_reviewers(&patterns(), &p, &comments),
        ["ext-reviewer"]
    );
    assert_eq!(
        ids(&parsed(
            &p,
            &comments,
            &["ext-reviewer", "craft-poster"],
            true,
            Knobs::default()
        )),
        ["FR-RACE-def456"]
    );
}

const MARK: &str = "<!-- review:request-0a1b2c:1 -->";

/// fluence-review as it posts on a PR: a `<Severity>: <title>` root comment with its mark, from the author's account.
fn fluence(id: u64, first: &str) -> Comment {
    let body = format!(
        "{first}\n\nTrigger: a reply arrives late.\n\nImpact: a critical section is skipped.\n\n{MARK}"
    );
    comment(id, &body, &json!({ "user": { "login": "pr-author" } }))
}

#[test]
fn fluence_reviews_own_marks_name_the_reviewer_but_never_the_pr_author() {
    let p = patterns();
    let comments = [
        fluence(1, "Important: the late reply is lost"),
        comment(
            2,
            "a human note",
            &json!({ "user": { "login": "second-reviewer" } }),
        ),
    ];
    let feedback = "Review: 1 Important new.\n\n<!-- review:feedback\nTo the coding agent -->";
    let view = pr(&[review(
        feedback,
        "2026-10-01T10:05:00Z",
        &json!({ "author": { "login": "pr-author" } }),
    )]);
    assert_eq!(
        default_reviewers(&p, &view, &comments),
        ["second-reviewer"],
        "the default would leave the author out"
    );
    assert_eq!(
        detect_reviewer(&p, &view, &comments),
        Err(
            "fluence-review marks posted only by the PR author pr-author: pass --reviewer pr-author to measure them"
                .to_owned()
        ),
        "never the PR author without --reviewer"
    );
    let poster =
        |body: &str, login: &str| [comment(5, body, &json!({ "user": { "login": login } }))];
    for body in [
        "x <!-- snitch:run1:src9 -->",
        "Review: 1 Nit new.\n\n<!-- review:feedback\nTo the coding agent -->",
        &format!("Nit: x\n\n{MARK}"),
    ] {
        assert_eq!(
            detect_reviewer(&p, &pr(&[]), &poster(body, "bot-poster")),
            Ok((strings(&["bot-poster"]), true)),
            "{body}"
        );
    }
    let prose = [comment(5, "see FR-RACE-abc123 in the log", &none())];
    assert_eq!(
        detect_reviewer(&p, &pr(&[]), &prose),
        Ok((strings(&["ext-reviewer"]), false)),
        "a bare id in prose is no mark"
    );
    for body in [
        "> ## Fluence Review · repo#7 @ abc\n\nI disagree",
        "> - **FR-RACE-abc123** · must-fix · verified · RACE\n\nnot a race",
    ] {
        assert_eq!(
            detect_reviewer(&p, &pr(&[]), &poster(body, "quoter")),
            Ok((strings(&["quoter"]), false)),
            "{body}"
        );
    }
}

#[test]
fn both_severity_vocabularies_read_each_with_its_tier() {
    let comments = [
        fluence(1, "Critical: data is lost"),
        fluence(2, "Important: the late reply is lost"),
        fluence(3, "Nit: a name is vague"),
        fluence(4, "Pre-existing: the base has it too"),
        comment(
            5,
            "- **FR-RACE-abc123** · should-fix · verified · RACE",
            &none(),
        ),
        comment(6, "FR-X-000000 optional naming", &none()),
    ];
    let got = parsed(
        &pr(&[]),
        &comments,
        &["pr-author", "ext-reviewer"],
        false,
        Knobs {
            fluence: true,
            ..Knobs::default()
        },
    );
    let read: Vec<(&str, Option<&str>, Option<&str>)> = got
        .findings
        .iter()
        .map(|f| (f.id.as_str(), f.sev.as_deref(), f.tier.as_deref()))
        .collect();
    assert_eq!(
        read,
        [
            ("r1", Some("critical"), Some("must-fix")),
            ("r2", Some("important"), Some("should-fix")),
            ("r3", Some("nit"), Some("optional")),
            ("r4", Some("pre-existing"), None),
            ("r5", Some("should-fix"), Some("should-fix")),
            ("r6", Some("optional"), Some("optional")),
        ]
    );
}

#[test]
fn a_generic_reviewers_line_opening_with_a_fluence_word_is_no_severity() {
    let comments = [
        comment(
            1,
            "Important to note: the lock is held across the await",
            &none(),
        ),
        comment(
            2,
            "Critical path:\nnit picking aside, this is should-fix",
            &none(),
        ),
        comment(3, "Nit: naming", &none()),
    ];
    let got = parsed(
        &pr(&[]),
        &comments,
        &["ext-reviewer"],
        false,
        Knobs::default(),
    );
    let sev: Vec<Option<&str>> = got.findings.iter().map(|f| f.sev.as_deref()).collect();
    assert_eq!(sev, [None, Some("should-fix"), None]);
}

#[test]
fn with_fluence_marks_only_marked_comments_are_the_reviewers() {
    let author = |id, body: &str, root: Option<u64>| {
        let mut over = json!({ "user": { "login": "pr-author" } });
        if let Some(root) = root {
            over["in_reply_to_id"] = json!(root);
        }
        comment(id, body, &over)
    };
    let comments = [
        fluence(1, "Important: the late reply is lost"),
        author(2, "Important: my own note on the PR", None),
        author(
            3,
            "Fixed in b743def6: the test now asserts the body.",
            Some(1),
        ),
        author(
            4,
            &format!("Still present at 3800674e796d.\n\n{MARK}"),
            Some(1),
        ),
        author(5, &format!("Fixed in 7249e18fdac0.\n\n{MARK}"), Some(1)),
    ];
    assert_eq!(
        ids(&parsed(
            &pr(&[]),
            &comments,
            &["pr-author"],
            false,
            Knobs {
                marked: true,
                ..Knobs::default()
            }
        )),
        ["r1"]
    );
    let author = strings(&["pr-author"]);
    let r = status_replies(&patterns(), &comments, &author, &author);
    let got: Vec<(&str, &str)> = r[&1f64.to_bits()]
        .iter()
        .map(|x| (x.status.as_str(), x.sha.as_str()))
        .collect();
    assert_eq!(
        got,
        [("still present", "3800674e796d"), ("fixed", "7249e18fdac0")]
    );
}

#[test]
fn the_exclude_pattern_drops_the_new_format_by_its_first_line_or_its_body_heading() {
    let body = format!(
        "## Must fix\n- **FR-WIRE-111111** · must-fix · verified\n## Seen before\n- **FR-RACE-222222** · should-fix · verified\n{MARK}"
    );
    let comments = [
        fluence(1, "Pre-existing: the base has it too"),
        fluence(2, "Important: Open question: is the fence needed?"),
        fluence(3, "Nit: kept"),
    ];
    let view = pr(&[review(
        &body,
        "2026-10-02T00:00:00Z",
        &json!({ "author": { "login": "pr-author" } }),
    )]);
    let ex = Regex::new("(?i)pre-existing|question|seen before|not.verified").unwrap();
    let with = |id: bool| {
        parsed(
            &view,
            &comments,
            &["pr-author"],
            id,
            Knobs {
                ex: Some(&ex),
                fluence: true,
                marked: true,
                aside: false,
            },
        )
    };
    let got = with(true);
    let read: Vec<(&str, Option<&str>)> = got
        .findings
        .iter()
        .map(|f| (f.id.as_str(), f.sev.as_deref()))
        .collect();
    assert_eq!(read, [("FR-WIRE-111111", Some("must-fix"))]);
    assert_eq!(
        got.excluded, 1,
        "the inline comments carry no FR- id, so only the Seen before item is dropped"
    );
    let inline = with(false);
    assert_eq!(ids(&inline), ["r3"]);
    assert_eq!(inline.excluded, 2);
}

#[test]
fn pre_existing_findings_set_aside_are_counted_on_their_own() {
    let comments = [
        fluence(1, "Pre-existing: the base has it too"),
        fluence(2, "Important: the late reply is lost"),
    ];
    let run = |aside: bool| {
        parsed(
            &pr(&[]),
            &comments,
            &["pr-author"],
            false,
            Knobs {
                fluence: true,
                marked: true,
                aside,
                ex: None,
            },
        )
    };
    let aside = run(true);
    assert_eq!(
        (ids(&aside), aside.excluded, aside.pre_existing),
        (vec!["r2"], 0, 1)
    );
    let kept = run(false);
    assert_eq!((ids(&kept), kept.pre_existing), (vec!["r1", "r2"], 0));
}

/// Copied from fluence-review's comments on a real PR, the prose shortened and the path anonymised; the marks are
/// byte-exact. The root and the reviewer's status reply carry a mark, the author's own "Fixed in" reply none.
#[test]
fn fluence_reviews_real_comments_read_as_one_finding_with_its_marked_reply() {
    let base = json!({
        "user": { "login": "pr-author" },
        "path": "src/api/subnet_tests.rs",
        "line": 151,
        "original_line": 155,
        "original_commit_id": "da02edcead0aefab2ee0539807eb00c3f6ce0216",
    });
    let from_real = |over: Value| {
        Comment::read(&obj(&crate::external::fixtures::merged(
            base.clone(),
            &over,
        )))
    };
    let comments = [
        from_real(
            json!({ "id": 4_579_538_408_u64, "created_at": "2026-11-15T18:04:52Z", "body": "Important: Equal-revision test accepts the wrong conflict reason\n\nTrigger: An equal-revision mismatch returns another 409.\n\nMechanism: The test asserts only status.\n\nImpact: Callers could abandon a valid update.\n\nFix: Assert the error body for both mismatches.\n\n<!-- review:request-118fe7079f10b18136ead8b0b3b4d642b9a034574e0ec80aad964d45762b9ec7:1 -->" }),
        ),
        from_real(
            json!({ "id": 4_579_548_827_u64, "created_at": "2026-11-15T18:07:52Z", "in_reply_to_id": 4_579_538_408_u64, "body": "Fixed in b743def6: both mismatches now assert the error body; matching replays still assert 200 with no write." }),
        ),
        from_real(
            json!({ "id": 4_579_678_970_u64, "created_at": "2026-11-15T18:41:13Z", "in_reply_to_id": 4_579_538_408_u64, "body": "Fixed in b743def687c0.\n\n<!-- review:request-915a3be02ae9b346986fd0cc15d1e7d2769394c7706d3d0f42bfd319577c3797:thread:PRRT_kwDOMdhCSs63sPjO -->" }),
        ),
    ];
    let mut view = pr(&[]);
    view.commits = vec!["da02edcead0aefab2ee0539807eb00c3f6ce0216".to_owned()];
    let p = patterns();
    assert_eq!(detect_reviewer(&p, &view, &comments), Err(
            "fluence-review marks posted only by the PR author pr-author: pass --reviewer pr-author to measure them"
                .to_owned()
        ));
    let got = parsed(
        &view,
        &comments,
        &["pr-author"],
        false,
        Knobs {
            fluence: true,
            marked: true,
            ..Knobs::default()
        },
    );
    let read: Vec<_> = got
        .findings
        .iter()
        .map(|f| (f.id.as_str(), f.sev.as_deref(), f.tier.as_deref(), f.line))
        .collect();
    assert_eq!(
        read,
        [(
            "r4579538408",
            Some("important"),
            Some("should-fix"),
            Some(151.0)
        )]
    );
    let author = strings(&["pr-author"]);
    let r = status_replies(&p, &comments, &author, &author);
    let got: Vec<(&str, &str)> = r[&4_579_538_408f64.to_bits()]
        .iter()
        .map(|x| (x.status.as_str(), x.sha.as_str()))
        .collect();
    assert_eq!(got, [("fixed", "b743def687c0")]);
}
