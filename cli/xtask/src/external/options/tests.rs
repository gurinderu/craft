use super::{NAMES, options, pairs};

#[test]
fn separated_lone_dash_is_a_string_value_for_every_option() {
    for name in NAMES {
        let args = [format!("--{name}"), "-".to_owned()];
        assert_eq!(pairs(&args).unwrap(), [(name, "-".to_owned())], "{name}");
    }
}

#[test]
fn longer_dash_prefixed_values_are_ambiguous_when_separated() {
    for name in NAMES {
        for value in ["-x", "--", "--reviewer"] {
            let args = [format!("--{name}"), value.to_owned()];
            assert_eq!(
                pairs(&args).unwrap_err(),
                format!(
                    "Option '--{name} <value>' argument is ambiguous: give it as --{name}=<value>"
                ),
                "{args:?}"
            );
        }
    }
}

#[test]
fn inline_dash_prefixed_values_are_unambiguous_for_every_option() {
    for name in NAMES {
        for value in ["-", "-x", "--", "--reviewer"] {
            let args = [format!("--{name}={value}")];
            assert_eq!(
                pairs(&args).unwrap(),
                [(name, value.to_owned())],
                "{args:?}"
            );
        }
    }
}

#[test]
fn lone_dash_reaches_reviewers_patterns_and_paths() {
    let mut args = ["--repo=a/b", "--pr=1", "--reviewer=first"]
        .map(str::to_owned)
        .to_vec();
    for name in &NAMES[2..] {
        args.extend([format!("--{name}"), "-".to_owned()]);
    }
    args.push("--".to_owned());
    let opts = options(&args).unwrap();
    assert_eq!(opts.reviewers.unwrap(), ["first", "-"]);
    for re in [opts.id_re, opts.ex_re, opts.sev_re] {
        assert_eq!(re.unwrap().as_str(), "-");
    }
    for path in [
        opts.runs_dir,
        opts.project,
        opts.cache_dir,
        opts.decisions,
        opts.json,
    ] {
        assert_eq!(path.as_deref(), Some("-"));
    }
}

#[test]
fn lone_dash_still_fails_repository_and_pr_validation() {
    for (args, why) in [
        (["--repo", "-", "--pr=1"], "--repo <owner/name> is required"),
        (["--repo=a/b", "--pr", "-"], "--pr -: not a PR number"),
    ] {
        assert_eq!(options(&args.map(str::to_owned)).unwrap_err(), why);
    }
}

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
    for first in ["file", "--pr=2", "--unknown", "--", "-", ""] {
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
