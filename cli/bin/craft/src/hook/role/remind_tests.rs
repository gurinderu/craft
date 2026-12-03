//! The prompt text is one line for every kind of request, so once said it covers them all
//! (realm @nick/craft, node #854). The prompts in another script are spelled by code point.

use serde_json::{Value, json};

use super::super::kind::Kind;
use super::{REMINDER, repeat_of};

fn spoke(kind: &str) -> Value {
    json!({ "event": "UserPromptSubmit", "session": "s1", "spoke": true, "kind": kind })
}

fn opencode_spoke(kind: &str) -> Value {
    json!({ "event": "chat.message", "session": "s1", "spoke": true, "kind": kind })
}

const ALL: [Kind; 3] = [Kind::Findings, Kind::Review, Kind::OtherLanguage];

#[test]
fn the_text_said_for_any_kind_covers_every_kind() {
    for said in ["findings", "review", "other-language"] {
        for log in [vec![spoke(said)], vec![opencode_spoke(said)]] {
            for kind in [Kind::Findings, Kind::Review] {
                assert_eq!(
                    repeat_of(&log, "s1", kind, "fix it"),
                    Some("already-said"),
                    "{kind:?} after {said}"
                );
            }
            assert_eq!(
                repeat_of(
                    &log,
                    "s1",
                    Kind::OtherLanguage,
                    "\u{43F}\u{43E}\u{441}\u{43C}\u{43E}\u{442}\u{440}\u{438} PR"
                ),
                Some(REMINDER),
                "{said}"
            );
            assert_eq!(
                repeat_of(&log, "s1", Kind::OtherLanguage, "\u{43E}\u{43A}"),
                Some("no-work-sign"),
                "{said}"
            );
        }
    }
}

#[test]
fn nothing_said_in_this_context_leaves_the_text_to_be_said() {
    let compacted = json!({ "event": "SessionStart", "session": "s1", "source": "compact" });
    let silent =
        json!({ "event": "UserPromptSubmit", "session": "s1", "spoke": false, "kind": "review" });
    let reminder = json!({ "event": "UserPromptSubmit", "session": "s1", "spoke": true, "kind": "other-language", "reason": REMINDER });
    let subagent = json!({ "event": "chat.message", "session": "s1", "spoke": true, "agent": "general", "kind": "review" });
    for log in [
        vec![],
        vec![spoke("findings"), compacted],
        vec![silent],
        vec![reminder],
        vec![subagent],
        vec![
            json!({ "event": "UserPromptSubmit", "session": "s2", "spoke": true, "kind": "review" }),
        ],
    ] {
        for kind in ALL {
            assert_eq!(
                repeat_of(&log, "s1", kind, "PR #3"),
                None,
                "{kind:?} {log:?}"
            );
        }
    }
}
