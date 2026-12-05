use clap::Parser;

use super::{StartArgs, options};

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    start: StartArgs,
}

fn start(argv: &[&str]) -> Result<StartArgs, clap::Error> {
    Cli::try_parse_from(["craft", "--run-dir", "/r"].iter().chain(argv)).map(|c| c.start)
}

#[test]
fn the_launchers_recall_reaches_the_triages_arguments() {
    let a = start(&["--no-recall", "--recall-degraded=store down"]).unwrap();
    let o = options(&a).unwrap();
    assert!(o.args.no_recall);
    assert_eq!(o.args.recall_degraded.as_deref(), Some("store down"));
    let plain = options(&start(&[]).unwrap()).unwrap();
    assert!(!plain.args.no_recall);
    assert_eq!(plain.args.recall_degraded, None);
}

#[test]
fn recall_degraded_needs_no_recall_an_equals_sign_and_a_text() {
    for argv in [
        &["--recall-degraded=down"][..],
        &["--no-recall", "--recall-degraded", "down"][..],
        &["--no-recall", "--recall-degraded="][..],
        &["--no-recall", "--recall-degraded= \u{1b} "][..],
    ] {
        assert!(start(argv).is_err(), "{argv:?}");
    }
}
