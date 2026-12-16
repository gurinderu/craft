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
    for (tool, before) in [
        (
            "mkdir",
            "PATH=${PATH#*:} mkdir \"$@\"\n[ \"$1\" = -m ] || exit 0",
        ),
        ("cp", ":"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let parent = tmp.path();
        let mut cmd = intercept(parent, tool, &format!("{before}\nkill -TERM \"$PPID\""));
        assert_eq!(cmd.status().unwrap().code(), Some(1));
        assert_eq!(fs::read_dir(parent).unwrap().count(), 1);
        assert!(package(&checkout(), &parent.join("-package")));
    }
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
    assert!(!tmp.path().join("-package.old/-package").exists());
}

#[test]
fn publication_uses_the_built_package_after_a_stage_rename() {
    for tool in ["cp", "mv"] {
        let tmp = tempfile::tempdir().unwrap();
        let script = format!(
            "if [ ! -f \"$OUT.path\" ]; then\n{REPLACE_STAGE}else PATH=${{PATH#*:}}; fi\nexec {tool} \"$@\""
        );
        let out = intercept(tmp.path(), tool, &script).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        let to = tmp.path().join("-package");
        assert!(to.join("plugin.json").is_file());
        assert!(
            to.join("craft/integrations/shared/craft-fetch-http.sh")
                .is_file()
        );
        assert!(!to.join("theirs").exists());
        let stage = fs::read_to_string(tmp.path().join("-package.path")).unwrap();
        let other = Path::new(stage.trim()).join("-package");
        assert!(other.join("theirs").is_file());
        assert_eq!(fs::read_dir(other).unwrap().count(), 1);
    }
}

#[test]
fn empty_replacement_survives_success() {
    let tmp = tempfile::tempdir().unwrap();
    let script = format!(
        "{REPLACE_STAGE}rm \"$stage/-package/theirs\"\nrmdir \"$stage/-package\"\nexec mv \"$@\""
    );
    let out = intercept(tmp.path(), "mv", &script).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let stage = fs::read_to_string(tmp.path().join("-package.path")).unwrap();
    assert!(Path::new(stage.trim()).is_dir());
    assert!(String::from_utf8_lossy(&out.stderr).contains(stage.trim()));
}

#[test]
fn late_signal_does_not_undo_success() {
    for after in ["kill -TERM \"$PPID\"", "exit 42"] {
        let tmp = tempfile::tempdir().unwrap();
        let script = format!("PATH=${{PATH#*:}} mv \"$@\"\n{after}");
        let out = intercept(tmp.path(), "mv", &script).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(tmp.path().join("-package/plugin.json").is_file());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}

#[test]
fn a_package_taken_after_publication_is_no_longer_ours_to_clean() {
    for replacement in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let after = if replacement {
            "mkdir \"$OUT\"\ntouch \"$OUT/theirs\""
        } else {
            ":"
        };
        let script = format!("PATH=${{PATH#*:}}\nmv \"$@\"\nmv \"$OUT\" \"$OUT.taken\"\n{after}");
        let out = intercept(tmp.path(), "mv", &script).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("destination was not published"));
        assert!(tmp.path().join("-package.taken/plugin.json").is_file());
        assert_eq!(tmp.path().join("-package/theirs").is_file(), replacement);
        assert_eq!(
            fs::read_dir(tmp.path()).unwrap().count(),
            2 + usize::from(replacement)
        );
    }
}

#[test]
fn publication_never_writes_through_a_competing_directory_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    let target = tmp.path().join("unrelated");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep"), "original").unwrap();
    let script = "ln -s \"$TARGET\" \"$OUT\"\nPATH=${PATH#*:} exec mv \"$@\"";
    let out = intercept(tmp.path(), "mv", script)
        .env("TARGET", &target)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(fs::read_link(tmp.path().join("-package")).unwrap(), target);
    assert_eq!(fs::read_to_string(target.join("keep")).unwrap(), "original");
    assert_eq!(fs::read_dir(target).unwrap().count(), 1);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 3);
}

#[test]
fn alias_to_the_build_does_not_count_as_publication() {
    let tmp = tempfile::tempdir().unwrap();
    let script = "ln -s \"$(pwd -P)\" \"$OUT\"";
    let out = intercept(tmp.path(), "mv", script).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("destination was not published"));
    assert!(tmp.path().join("-package").is_symlink());
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
}

#[test]
fn cleanup_failure_warns_after_publication() {
    let tmp = tempfile::tempdir().unwrap();
    let out = intercept(tmp.path(), "rmdir", "exit 1").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(tmp.path().join("-package/plugin.json").is_file());
    assert!(String::from_utf8_lossy(&out.stderr).contains(".craft-agy."));
}

#[test]
fn diagnostic_write_errors_do_not_change_publication_or_skip_cleanup() {
    for (tool, status) in [("mv", 1), ("rmdir", 0)] {
        let tmp = tempfile::tempdir().unwrap();
        let mut cmd = intercept(tmp.path(), tool, "exit 1");
        let readonly = fs::File::open(tmp.path().join("bin").join(tool)).unwrap();
        assert_eq!(cmd.stderr(readonly).status().unwrap().code(), Some(status));
        assert_eq!(
            tmp.path().join("-package/plugin.json").is_file(),
            status == 0
        );
        if status != 0 {
            assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
        }
    }
}

#[test]
fn workspace_entry_refuses_a_populated_or_linked_substitute() {
    for tool in ["mktemp", "mkdir"] {
        let tmp = tempfile::tempdir().unwrap();
        let victim = tmp.path().join("victim");
        fs::create_dir(&victim).unwrap();
        let script = if tool == "mktemp" {
            "PATH=${PATH#*:}\nd=$(mktemp \"$@\")\nmv \"$d\" \"$OUT.old\"\nln -s \"$VICTIM\" \"$d\"\necho \"$d\""
        } else {
            fs::write(victim.join("plugin.json"), "theirs").unwrap();
            "PATH=${PATH#*:}\nmkdir \"$@\"\n[ \"$1\" = -m ] || exit 0\nmv ./-package \"$OUT.old\"\nmv \"$VICTIM\" ./-package\npwd -P > \"$OUT.stage\""
        };
        let out = intercept(tmp.path(), tool, script)
            .env("VICTIM", &victim)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{out:?}");
        if tool == "mktemp" {
            assert_eq!(fs::read_dir(victim).unwrap().count(), 0);
            assert!(String::from_utf8_lossy(&out.stderr).contains("private directory changed"));
            continue;
        }
        let stage = fs::read_to_string(tmp.path().join("-package.stage")).unwrap();
        let others = Path::new(stage.trim()).join("-package");
        assert_eq!(
            fs::read_to_string(others.join("plugin.json")).unwrap(),
            "theirs"
        );
        assert_eq!(fs::read_dir(others).unwrap().count(), 1);
    }
}
