use super::super::command::recognize;
use super::reason;

/// The commands the refusal's waiver instruction shows, their `…` filled in.
fn shown(reason: &str) -> Vec<String> {
    reason
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|s| s.contains("CRAFT_REREVIEW_WAIVED=1") && s.contains('…'))
        .map(|s| s.replace('…', "7 -b ok"))
        .collect()
}

#[test]
fn the_waiver_the_refusal_shows_waives_a_reply_that_is_not_the_first_command() {
    let said = reason("https://github.com/o/r/pull/7", "a", "b");
    assert!(!said.contains("nowhere else"), "{said}");
    let followed = shown(&said);
    assert_eq!(followed.len(), 3, "{followed:?}");
    assert!(
        followed
            .iter()
            .any(|c| c.contains("CRAFT_REREVIEW_WAIVED=1 timeout 30 gh")),
        "{followed:?}: the waiver in front of a wrapper"
    );
    for command in followed {
        let unwaived = command
            .replace("CRAFT_REREVIEW_WAIVED=1 ", "")
            .replace("export CRAFT_REREVIEW_WAIVED=1; ", "");
        assert!(unwaived.starts_with("cd x && "), "{command}");
        let before = recognize(&unwaived);
        assert!(before.is_some_and(|p| !p.waived), "{unwaived}");
        assert!(recognize(&command).is_some_and(|p| p.waived), "{command}");
    }
}
