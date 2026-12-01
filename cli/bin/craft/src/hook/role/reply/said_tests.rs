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
    let before = "cd x && gh pr comment 7 -b ok";
    assert!(recognize(before).is_some_and(|p| !p.waived));
    let followed = shown(&reason("https://github.com/o/r/pull/7", "a", "b"));
    assert_eq!(followed.len(), 2, "{followed:?}");
    for command in followed {
        let unwaived = command
            .replace("CRAFT_REREVIEW_WAIVED=1 ", "")
            .replace("export CRAFT_REREVIEW_WAIVED=1; ", "");
        assert_eq!(
            unwaived, before,
            "{command}: the instruction followed on {before}"
        );
        assert!(recognize(&command).is_some_and(|p| p.waived), "{command}");
    }
}
