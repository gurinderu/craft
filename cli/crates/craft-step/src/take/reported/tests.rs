use super::name_host_errors;
use crate::handoff::{Aside, NO_ANSWER, answers_dir};
use crate::take::{Hold, take_pending};
use crate::test_kind::{Plain, task};
use crate::{Task, TaskState};

const SAID: &str = "provider.internal: upstream exploded";

/// A task whose agent wrote no answer, taken: its failure the bare missing answer.
fn unanswered(dir: &std::path::Path) -> Task<Plain> {
    let mut tasks = [task()];
    let mut aside = Aside::default();
    take_pending(dir, &mut tasks, None, Hold::Nothing, &mut aside).unwrap();
    let [t] = tasks;
    assert_eq!(t.error.as_deref(), Some(NO_ANSWER));
    t
}

#[test]
fn a_missing_answer_names_the_error_its_host_reported() {
    let d = tempfile::tempdir().unwrap();
    let mut tasks = [unanswered(d.path())];
    name_host_errors(&mut tasks, &[format!("t={SAID}")]);
    assert_eq!(
        tasks[0].error.as_deref(),
        Some(format!("{NO_ANSWER}; its host reported: {SAID}").as_str())
    );
}

#[test]
fn a_task_failed_on_its_last_retry_names_it_too() {
    let d = tempfile::tempdir().unwrap();
    let mut t = unanswered(d.path());
    t.state = TaskState::Failed;
    let mut tasks = [t];
    name_host_errors(&mut tasks, &[format!("t={SAID}")]);
    assert!(tasks[0].error.as_deref().unwrap().ends_with(SAID));
}

#[test]
fn only_a_missing_answer_of_a_task_the_host_named_is_renamed() {
    let d = tempfile::tempdir().unwrap();
    // No report, another task's, a blank line and an entry with no `=`: the bare missing answer.
    for reported in [
        vec![],
        vec![format!("other={SAID}")],
        vec!["t=  ".to_owned()],
        vec![SAID.to_owned()],
    ] {
        let mut tasks = [unanswered(d.path())];
        name_host_errors(&mut tasks, &reported);
        assert_eq!(tasks[0].error.as_deref(), Some(NO_ANSWER), "{reported:?}");
    }
    // An answer that came back off its schema keeps its own reason.
    let answers = answers_dir(d.path());
    std::fs::create_dir_all(&answers).unwrap();
    std::fs::write(answers.join("t.json"), "{}").unwrap();
    let mut tasks = [task()];
    let mut aside = Aside::default();
    take_pending(d.path(), &mut tasks, None, Hold::Nothing, &mut aside).unwrap();
    let refused = tasks[0].error.clone();
    assert!(refused.as_deref().is_some_and(|e| e != NO_ANSWER));
    name_host_errors(&mut tasks, &[format!("t={SAID}")]);
    assert_eq!(tasks[0].error, refused);
    // An answered task has no failure to name.
    let mut answered = task();
    answered.state = TaskState::Answered;
    let mut tasks = [answered];
    name_host_errors(&mut tasks, &[format!("t={SAID}")]);
    assert_eq!(tasks[0].error, None);
}

/// A task missing from the answers handed in (`--answers`) is named by its host's error as one
/// with no answer file is (realm @nick/craft, node #639).
#[test]
fn a_task_missing_from_the_answers_handed_in_names_the_error_its_host_reported() {
    let d = tempfile::tempdir().unwrap();
    let mut tasks = [task()];
    let given = serde_json::Map::new();
    let mut aside = Aside::default();
    take_pending(
        d.path(),
        &mut tasks,
        Some(&given),
        Hold::Nothing,
        &mut aside,
    )
    .unwrap();
    let missing = tasks[0].error.clone().unwrap();
    name_host_errors(&mut tasks, &[format!("t={SAID}")]);
    assert_eq!(
        tasks[0].error.as_deref(),
        Some(format!("{missing}; its host reported: {SAID}").as_str())
    );
}

/// The retry's prompt says the host reported an error and never its words, which may quote the
/// provider or the repository; the task's failure keeps them for the record (realm @nick/craft,
/// node #639).
#[test]
fn the_retry_s_prompt_carries_none_of_the_host_s_words() {
    let d = tempfile::tempdir().unwrap();
    for given in [None, Some(serde_json::Map::new())] {
        let mut tasks = [task()];
        let mut aside = Aside::default();
        take_pending(
            d.path(),
            &mut tasks,
            given.as_ref(),
            Hold::Nothing,
            &mut aside,
        )
        .unwrap();
        name_host_errors(&mut tasks, &[format!("t={SAID}")]);
        assert!(tasks[0].error.as_deref().unwrap().ends_with(SAID));
        let prompt = tasks[0].prompt_text();
        assert!(!prompt.contains("upstream exploded"), "{prompt}");
        assert!(
            prompt.contains("; its host reported an error. Answer again"),
            "{prompt}"
        );
    }
}
