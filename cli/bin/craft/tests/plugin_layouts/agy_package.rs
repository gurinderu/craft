//! Interleave an installer with other writers without sleeps or a shared destination.

use super::{agy::package, checkout, codex_copy, common};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

#[test]
fn failed_copy_frees_only_its_own_destination_for_retry() {
    let tmp = tempfile::tempdir().unwrap();
    let from = tmp.path().join("source");
    let to = tmp.path().join("new package");
    codex_copy(&from);
    let last = "integrations/shared/craft-fetch-http.sh";
    fs::remove_file(from.join(last)).unwrap();
    assert!(!package(&from, &to));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    fs::copy(checkout().join(last), from.join(last)).unwrap();
    assert!(package(&from, &to));
    assert!(to.join("craft").join(last).is_file());
    assert_eq!(
        fs::metadata(&to).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let mine = to.join("keep");
    fs::write(&mine, "existing").unwrap();
    assert!(!package(&from, &to));
    assert_eq!(fs::read_to_string(mine).unwrap(), "existing");
}

fn intercept(parent: &Path, tool: &str, script: &str) -> Command {
    let bin = parent.join("bin");
    fs::create_dir(&bin).unwrap();
    common::write_executable(&bin.join(tool), &format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
    let path = env::var_os("PATH").unwrap();
    let mut cmd = Command::new("sh");
    cmd.arg(checkout().join("integrations/agy/package.sh"))
        .arg("-package")
        .current_dir(parent)
        .env("OUT", parent.join("-package"))
        .env(
            "PATH",
            env::join_paths(std::iter::once(bin).chain(env::split_paths(&path))).unwrap(),
        );
    cmd
}

#[test]
fn another_installer_can_claim_the_destination_until_publication() {
    for finish in ["exit 42", "PATH=${PATH#*:} exec cp \"$@\""] {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path();
        let script = format!(
            r#"
if [ ! -f "$OUT/theirs" ]; then
    mkdir "$OUT"
    touch "$OUT/theirs"
fi
{finish}"#
        );
        let out = intercept(parent, "cp", &script).output().unwrap();
        assert!(!out.status.success());
        let to = parent.join("-package");
        assert!(to.join("theirs").is_file());
        assert_eq!(fs::read_dir(to).unwrap().count(), 1);
        assert_eq!(fs::read_dir(parent).unwrap().count(), 2);
    }
}

#[test]
fn publication_refuses_an_empty_competitor_and_a_silent_skip() {
    for action in ["PATH=${PATH#*:} exec mv \"$@\"", "exit 0"] {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path();
        let script = format!("mkdir \"$OUT\"\n{action}");
        let out = intercept(parent, "mv", &script).output().unwrap();
        assert!(!out.status.success());
        assert_eq!(fs::read_dir(parent.join("-package")).unwrap().count(), 0);
        assert_eq!(fs::read_dir(parent).unwrap().count(), 2);
    }
}

#[test]
fn interrupted_build_leaves_no_partial_package() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path();
    let mut cmd = intercept(parent, "cp", "kill -TERM \"$PPID\"");
    assert!(!cmd.status().unwrap().success());
    assert_eq!(fs::read_dir(parent).unwrap().count(), 1);
    assert!(package(&checkout(), &parent.join("-package")));
}
