//! What the run's summary says its agents said, on the opencode host (realm @nick/craft, node
//! #858).

use super::*;

/// As a consumer's audit on opencode ran: one task answered in prose with no answer block, three
/// times, its words on stdout and nothing on stderr; another answered that it could not look. The
/// summary names the first by its last words among the tasks with no answer, and the second
/// apart (realm @nick/craft, node #858).
#[tokio::test]
async fn the_summary_names_a_prose_reply_by_its_words_and_a_blocked_answer_apart() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into()]);
    let mut fake = bench.fake(vec![
        Spec("contracts", "PROSE", None),
        Spec("security", "BLOCKED", None),
    ]);
    fake.verdict = "Block (INCOMPLETE)";
    let answer = bench.drive(&fake).await;
    assert!(
        answer.text.contains(
            "## What the agents said\n\nThe tasks that gave no answer last wrote:\n\n- 3 task(s): `Then I will carry out the brief.`\n\nThe tasks that answered they could not look said:\n\n- 1 task(s): `cargo-audit not installed`"
        ),
        "{}",
        answer.text
    );
}
