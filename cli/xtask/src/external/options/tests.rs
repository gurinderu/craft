use super::options;

#[test]
fn trailing_terminator_keeps_preceding_options() {
    let args = ["--repo=a/b", "--pr", "1", "--reviewer=--", "--"].map(str::to_owned);
    let opts = options(&args).unwrap();
    assert_eq!(opts.repo, "a/b");
    assert_eq!(opts.prs, [1]);
    assert_eq!(opts.reviewers.unwrap(), ["--"]);
}

#[test]
fn first_token_after_terminator_is_positional() {
    for first in ["file", "--pr=2", "--unknown", "--", ""] {
        let args = ["--repo=a/b", "--pr=1", "--", first, "later"].map(str::to_owned);
        assert_eq!(
            options(&args).unwrap_err(),
            format!(
                "Unexpected argument '{first}'. This command does not take positional arguments"
            )
        );
    }
}

#[test]
fn option_waiting_for_a_value_distinguishes_terminator_from_end_of_input() {
    assert_eq!(
        options(&["--pr", "--"].map(str::to_owned)).unwrap_err(),
        "Option '--pr <value>' argument is ambiguous: give it as --pr=<value>"
    );
    assert_eq!(
        options(&["--pr".to_owned()]).unwrap_err(),
        "Option '--pr <value>' argument missing"
    );
}
