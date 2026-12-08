//! How a run that spent the gate's budget is named.

use super::spent::{SHOWN_MAX, shown};

#[test]
fn a_run_is_named_by_what_the_dev_shell_ran_without_cargos_json_switch() {
    let develop = [
        "--extra-experimental-features",
        "nix-command flakes",
        "develop",
        "--no-write-lock-file",
        ".",
        "-c",
        "cargo",
        "clippy",
        "--manifest-path",
        "cli/Cargo.toml",
        "--message-format=json",
    ];
    assert_eq!(
        shown("/nix/store/x/bin/nix", &develop),
        "cargo clippy --manifest-path cli/Cargo.toml"
    );
    assert_eq!(shown("semgrep", &["scan", "--json"]), "semgrep scan --json");
    assert_eq!(
        shown("sh", &["-c", "nix"]),
        "sh -c nix",
        "only nix's own `-c` is a dev shell's"
    );
    let long = "x".repeat(200);
    let cut = shown("tool", &[&long]);
    assert_eq!(cut.chars().count(), SHOWN_MAX + 1, "{cut}");
    assert!(cut.ends_with('…'), "{cut}");
}
