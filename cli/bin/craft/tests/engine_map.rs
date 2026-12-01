//! `craft engine-map` as a host runs it: the plugin root from `CRAFT_ROOT` (as `integrations/shared/craft-cli.sh`
//! sets it) or `--root`, the place on stdout and exit 0, a malformed command line or no root exit 2, a position that
//! reads back to nothing exit 1 with why.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn craft(args: &[&str], root: Option<&Path>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.arg("engine-map").args(args).env_remove("CRAFT_ROOT");
    if let Some(root) = root {
        cmd.env("CRAFT_ROOT", root);
    }
    cmd.output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

#[test]
fn a_position_reads_back_to_its_source_under_the_root_craft_cli_names() {
    let shipped =
        std::fs::read_to_string(checkout().join("integrations/claude-code/workflows/review.js"))
            .unwrap();
    let (i, line) = shipped
        .split('\n')
        .enumerate()
        .find(|(_, l)| l.contains("async function drive("))
        .unwrap();
    let column = line.find("async function drive(").unwrap() + 1;
    let at = format!("{}:{column}", i + 1);
    let out = craft(&["craft:review", &at], Some(&checkout()));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let printed = text(&out.stdout);
    assert!(
        printed.starts_with("integrations/shared/cli-review-steps.mjs:"),
        "{printed}"
    );
    assert!(
        printed
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("  async function drive("),
        "{printed}"
    );
    assert_eq!(printed.lines().count(), 2);
    let flag = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["engine-map", "--root"])
        .arg(checkout())
        .args(["review", &at])
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    assert_eq!(text(&flag.stdout), printed, "--root names the same root");
}

#[test]
fn a_bad_command_line_or_no_root_is_exit_2_and_an_unread_position_exit_1() {
    let root = checkout();
    for args in [&[][..], &["review"], &["review", "twelve"], &["", "1:1"]] {
        let out = craft(args, Some(&root));
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            text(&out.stderr)
                .starts_with("usage: craft engine-map <engine> workflow.js:<line>:<column>"),
            "{args:?}"
        );
        assert!(out.stdout.is_empty());
    }
    let none = craft(&["review", "1:1"], None);
    assert_eq!(none.status.code(), Some(2));
    assert!(
        text(&none.stderr).starts_with("craft engine-map: no plugin root"),
        "{}",
        text(&none.stderr)
    );
    let banner = craft(&["review", "1:1"], Some(&root));
    assert_eq!(banner.status.code(), Some(1));
    assert!(
        text(&banner.stderr).contains("maps to no source — the banner"),
        "{}",
        text(&banner.stderr)
    );
    assert!(banner.stdout.is_empty());
}

#[test]
fn an_unreadable_engine_names_the_file_and_exits_1_in_both_coordinate_forms() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("workflows/bad.js");
    std::fs::create_dir_all(&file).unwrap();
    let expected = std::fs::read(&file).unwrap_err();
    for at in ["workflow.js:1:1", "1:1"] {
        let out = craft(&["bad", at], Some(root.path()));
        assert_eq!(out.status.code(), Some(1), "{at}");
        assert_eq!(text(&out.stderr), format!("workflows/bad.js: {expected}\n"));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn an_oversized_coordinate_is_usage_but_an_overflowing_harness_shift_is_a_lookup_failure() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("workflows");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("sample.js"),
        "export const meta = {\n name: 'x'\n}\ncode",
    )
    .unwrap();
    let max = usize::MAX;
    let beyond = max as u128 + 1;
    for at in [format!("workflow.js:{beyond}:1"), format!("4:{beyond}")] {
        let out = craft(&["sample", &at], Some(root.path()));
        assert_eq!(out.status.code(), Some(2), "{at}");
        assert_eq!(text(&out.stderr), format!("{}\n", craft_engine_map::USAGE));
        assert!(out.stdout.is_empty());
    }
    let out = craft(
        &["sample", &format!("workflow.js:{max}:1")],
        Some(root.path()),
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        format!("workflow.js:{max}: file line is out of range\n")
    );
    assert!(out.stdout.is_empty());
}
