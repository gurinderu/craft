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
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(to.join("plugin.json")).unwrap()).unwrap();
    assert_eq!(manifest["name"], "craft");
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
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
    for (finish, code) in [("exit 42", 42), ("PATH=${PATH#*:} exec cp \"$@\"", 1)] {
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
        assert_eq!(out.status.code(), Some(code));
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

const REPLACE_STAGE: &str = r#"
PATH=${PATH#*:}
set -- "${OUT%/*}"/.craft-agy.* "$@"
stage=$1
shift
mv "$stage" "$OUT.old"
mkdir "$stage" "$stage/-package"
touch "$stage/-package/theirs"
echo "$stage" > "$OUT.path"
"#;

#[test]
fn failed_copy_leaves_a_substitute_stage_intact() {
    let tmp = tempfile::tempdir().unwrap();
    let script = format!("{REPLACE_STAGE}exit 42");
    let out = intercept(tmp.path(), "cp", &script).output().unwrap();
    assert_eq!(out.status.code(), Some(42));
    let stage = fs::read_to_string(tmp.path().join("-package.path")).unwrap();
    assert!(Path::new(stage.trim()).join("-package/theirs").is_file());
    assert!(!tmp.path().join("-package").exists());
}

#[test]
fn publication_uses_the_built_package_after_a_stage_rename() {
    let tmp = tempfile::tempdir().unwrap();
    let script = format!("{REPLACE_STAGE}exec mv \"$@\"");
    let out = intercept(tmp.path(), "mv", &script).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let to = tmp.path().join("-package");
    assert!(to.join("plugin.json").is_file());
    assert!(!to.join("theirs").exists());
    let stage = fs::read_to_string(tmp.path().join("-package.path")).unwrap();
    assert!(Path::new(stage.trim()).join("-package/theirs").is_file());
}

#[test]
fn late_signal_does_not_undo_success() {
    let tmp = tempfile::tempdir().unwrap();
    let script = "PATH=${PATH#*:} mv \"$@\"\nkill -TERM \"$PPID\"";
    let out = intercept(tmp.path(), "mv", script).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(tmp.path().join("-package/plugin.json").is_file());
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
}

#[test]
fn a_package_taken_after_publication_is_no_longer_ours_to_clean() {
    let tmp = tempfile::tempdir().unwrap();
    let script = "PATH=${PATH#*:}\nmv \"$@\"\nmv \"$OUT\" \"$OUT.taken\"";
    let out = intercept(tmp.path(), "mv", script).output().unwrap();
    assert!(!out.status.success());
    assert!(tmp.path().join("-package.taken/plugin.json").is_file());
}

#[test]
fn cleanup_failure_warns_after_publication() {
    let tmp = tempfile::tempdir().unwrap();
    let out = intercept(tmp.path(), "rmdir", "exit 1").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(tmp.path().join("-package/plugin.json").is_file());
    assert!(String::from_utf8_lossy(&out.stderr).contains(".craft-agy."));
}
