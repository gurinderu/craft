//! A run that answered despite refusals, and how much of what it was refused is kept (realm
//! @nick/craft, node #857).

use super::super::tests::host;
use super::super::*;
use super::support::*;
use crate::run::HostKind;

/// An answer given though the host refused some of the run's tool uses stands, and is said
/// degraded — the task named, each refusal once — never read as a clean pass; one given with no
/// refusal is plainly answered (realm @nick/craft, node #857).
#[test]
fn an_answer_despite_refusals_stands_and_is_said_degraded() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let got = outcome_of(
        &task,
        Ok(reply(&["read(/x)", "read(/x)", "bash(cat /y)"])),
        &host(HostKind::OpenCode),
    );
    assert_eq!(
        got,
        Outcome::AnsweredRefused(vec!["read(/x)".into(), "bash(cat /y)".into()])
    );
    assert_eq!(got.log_line(), None);
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&task.answer_file).unwrap()).unwrap();
    assert_eq!(written, serde_json::json!({"findings": []}));
    assert_eq!(
        outcome_of(&task, Ok(reply(&[])), &host(HostKind::OpenCode)),
        Outcome::Answered
    );
}

/// What a refused tool use was aimed at is the agent's to write: each is kept to one line of 200
/// characters, and a note lists ten of them and how many more (realm @nick/craft, node #857).
#[test]
fn refused_targets_are_kept_short_and_few() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let long = format!("/a\n{}", "b".repeat(500));
    let many: Vec<String> = (0..15).map(|i| format!("/r/{i}")).collect();
    let mut targets: Vec<&str> = vec![&long];
    targets.extend(many.iter().map(String::as_str));
    let got = outcome_of(
        &task,
        Err(denied(&targets, false)),
        &host(HostKind::OpenCode),
    );
    let Outcome::Blocked(what) = got else {
        panic!("{got:?}")
    };
    let kept_long = format!("external_directory for /a {}…", "b".repeat(174));
    assert_eq!(kept_long.chars().count(), 201);
    let listed: Vec<String> = std::iter::once(kept_long)
        .chain((0..9).map(|i| format!("external_directory for /r/{i}")))
        .chain(std::iter::once("and 6 more".to_owned()))
        .collect();
    assert_eq!(what, format!("OpenCode denied {}", listed.join("; ")));
    let answered = outcome_of(
        &task,
        Ok(reply(&["read(/x)", &format!("read({long})"), "read(/x)"])),
        &host(HostKind::OpenCode),
    );
    let Outcome::AnsweredRefused(refused) = answered else {
        panic!("{answered:?}")
    };
    assert_eq!(refused.len(), 2);
    assert_eq!(refused[0], "read(/x)");
    assert!(refused[1].ends_with('…') && !refused[1].contains('\n'));
    assert_eq!(refused[1].chars().count(), 201);
}
