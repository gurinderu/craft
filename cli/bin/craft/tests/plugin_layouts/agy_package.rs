//! Exercise the installed package and interleave its installer with other writers.

use super::{agy::package, checkout, codex_copy, common};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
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
    assert_discovery(&to);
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
    intercept_with(parent, tool, script, Command::new("sh"))
}

fn intercept_with(parent: &Path, tool: &str, script: &str, mut cmd: Command) -> Command {
    let bin = parent.join("bin");
    fs::create_dir(&bin).unwrap();
    common::write_executable(&bin.join(tool), &format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
    let path = env::var_os("PATH").unwrap();
    cmd.arg(checkout().join("integrations/agy/package.sh"))
        .arg("-package")
        .current_dir(parent)
        .env("OUT", parent.canonicalize().unwrap().join("-package"))
        .env(
            "PATH",
            env::join_paths(std::iter::once(bin).chain(env::split_paths(&path))).unwrap(),
        );
    cmd
}

const UNEXPECTED_START: &str = r#": > "$OUT.started"; exit 42"#;

#[test]
fn dangling_destination_is_refused_before_copying() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("-package");
    let target = tmp.path().join("missing");
    std::os::unix::fs::symlink(&target, &dest).unwrap();
    let out = intercept(tmp.path(), "cp", UNEXPECTED_START)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("destination already exists:"));
    assert_eq!(fs::read_link(dest).unwrap(), target);
    assert!(!target.try_exists().unwrap());
    assert!(!tmp.path().join("-package.started").try_exists().unwrap());
}

#[test]
fn unsupported_directory_identity_is_refused_before_staging() {
    let tmp = tempfile::tempdir().unwrap();
    let hook = tmp.path().join("no-identity");
    fs::write(
        &hook,
        r#"function [ { [[ ${2-} != -ef ]] && builtin [ "$@"; }"#,
    )
    .unwrap();
    let mut shell = Command::new("bash");
    shell.env("BASH_ENV", hook);
    let out = intercept_with(tmp.path(), "mktemp", UNEXPECTED_START, shell)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        out.stderr,
        b"craft: packaging requires directory identity checks through /dev/fd\n"
    );
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2); // bin and hook only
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
fn failed_copy_or_publication_leaves_a_substitute_stage_intact() {
    for (tool, code) in [("cp", 42), ("mv", 1)] {
        let tmp = tempfile::tempdir().unwrap();
        let script = format!("{REPLACE_STAGE}exit 42");
        let out = intercept(tmp.path(), tool, &script).output().unwrap();
        assert_eq!(out.status.code(), Some(code));
        if tool == "mv" {
            assert!(String::from_utf8_lossy(&out.stderr).contains("destination was not published"));
        }
        let stage = fs::read_to_string(tmp.path().join("-package.path")).unwrap();
        assert!(Path::new(stage.trim()).join("-package/theirs").is_file());
        assert!(!tmp.path().join("-package").exists());
        assert!(!tmp.path().join("-package.old/-package").exists());
    }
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
    let path = fs::canonicalize(stage.trim()).unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains(path.to_str().unwrap()));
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
        let script = format!(
            "PATH=${{PATH#*:}}\nmv \"$@\"\nmkdir \"$OUT.taken\"\nmv \"$OUT\" \"$OUT.taken/\"\n{after}"
        );
        let out = intercept(tmp.path(), "mv", &script).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("destination was not published"));
        let taken = tmp.path().join("-package.taken/-package");
        assert!(taken.join("plugin.json").is_file());
        assert!(
            taken
                .join("craft/integrations/shared/craft-cli.sh")
                .is_file()
        );
        assert!(taken.join("skills/craft-review/SKILL.md").is_file());
        assert_eq!(tmp.path().join("-package/theirs").is_file(), replacement);
        assert_eq!(
            fs::read_dir(tmp.path()).unwrap().count(),
            2 + usize::from(replacement)
        );
    }
}

#[test]
fn a_symlink_to_the_published_package_in_the_same_parent_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let script = r#"
PATH=${PATH#*:}
mv "$@"
mv "$OUT" "$OUT.taken"
ln -s "$OUT.taken" "$OUT"
[ . -ef "$OUT" ]
[ .. -ef "${OUT%/*}" ]
echo identities-match
"#;
    let out = intercept(tmp.path(), "mv", script).output().unwrap();
    assert_eq!(out.stdout, b"identities-match\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("destination was not published"));
    let taken = tmp.path().canonicalize().unwrap().join("-package.taken");
    assert_eq!(fs::read_link(tmp.path().join("-package")).unwrap(), taken);
    assert_discovery(&taken);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 3);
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
fn a_disappearing_alias_cannot_certify_a_skipped_move() {
    let tmp = tempfile::tempdir().unwrap();
    // Let the real -ef follow the link, then remove it before the next observation.
    let hook = tmp.path().join("interleave");
    fs::write(
        &hook,
        r#"
function [ {
    builtin [ "$@" || return 1
    if [[ $2 == -ef && $3 == "$OUT" ]]; then
        unlink "$OUT"
        mkdir "$OUT"
        touch "$OUT/theirs"
    fi
}
"#,
    )
    .unwrap();
    let mut shell = Command::new("bash");
    shell.env("BASH_ENV", hook);
    let out = intercept_with(tmp.path(), "mv", "ln -s \"$(pwd -P)\" \"$OUT\"", shell)
        .output()
        .unwrap();
    assert!(tmp.path().join("-package/theirs").is_file(), "{out:?}");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 3);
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
fn failed_setup_discards_only_an_empty_child_and_preserves_status() {
    for create in [":", "PATH=${PATH#*:} mkdir \"$@\""] {
        let tmp = tempfile::tempdir().unwrap();
        let script = format!("{create}\nexit 42");
        let out = intercept(tmp.path(), "mkdir", &script).output().unwrap();
        assert_eq!(out.status.code(), Some(42));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
    let tmp = tempfile::tempdir().unwrap();
    let script =
        "PATH=${PATH#*:} mkdir \"$@\"\ntouch ./-package/theirs\npwd -P > \"$OUT.stage\"\nexit 42";
    let out = intercept(tmp.path(), "mkdir", script).output().unwrap();
    assert_eq!(out.status.code(), Some(42));
    let stage = fs::read_to_string(tmp.path().join("-package.stage")).unwrap();
    assert!(Path::new(stage.trim()).join("-package/theirs").is_file());
    assert!(String::from_utf8_lossy(&out.stderr).contains(stage.trim()));
}

#[test]
fn failed_discard_reports_the_stage_without_masking_the_copy_failure() {
    for tool in ["rm", "rmdir"] {
        let tmp = tempfile::tempdir().unwrap();
        let mut cmd = intercept(tmp.path(), "cp", "exit 42");
        common::write_executable(&tmp.path().join("bin").join(tool), "#!/bin/sh\nexit 7\n")
            .unwrap();
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(42));
        assert!(String::from_utf8_lossy(&out.stderr).contains("could not remove private stage:"));
        assert!(!tmp.path().join("-package").exists());
        assert!(package(&checkout(), &tmp.path().join("-package")));
    }
}

fn limited_shell(parent: &Path) -> Command {
    let log = fs::File::options()
        .create_new(true)
        .append(true)
        .open(parent.join("log"))
        .unwrap();
    log.set_len(16 * 1024 * 1024).unwrap();
    let mut shell = Command::new("sh");
    shell.stderr(log).args([
        "-c",
        "ulimit -c 0 && ulimit -f 8192 && exec sh \"$@\"",
        "limit",
    ]);
    shell
}

#[test]
fn a_full_diagnostic_log_cannot_interrupt_cleanup() {
    for (tool, status) in [("mv", 1), ("rmdir", 0)] {
        let tmp = tempfile::tempdir().unwrap();
        let result = intercept_with(tmp.path(), tool, "exit 1", limited_shell(tmp.path()))
            .status()
            .unwrap();
        assert_eq!(result.code(), Some(status));
        assert_eq!(
            tmp.path().join("-package/plugin.json").is_file(),
            status == 0
        );
        if status != 0 {
            assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
        }
    }
}

fn tools_only(parent: &Path, tools: &[&str]) -> PathBuf {
    let bin = parent.join("bin");
    fs::create_dir(&bin).unwrap();
    let path = env::var_os("PATH").unwrap();
    for tool in tools {
        let src = env::split_paths(&path)
            .map(|p| p.join(tool))
            .find(|p| p.is_file())
            .unwrap();
        std::os::unix::fs::symlink(src.canonicalize().unwrap(), bin.join(tool)).unwrap();
    }
    bin
}

fn assert_discovery(plugin: &Path) {
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(plugin.join("plugin.json")).unwrap()).unwrap();
    let field = |key: &str| manifest.get(key).and_then(serde_json::Value::as_str);
    assert_eq!(field("name"), Some("craft"));
    assert_eq!(field("version"), Some(env!("CARGO_PKG_VERSION")));
    let skills = plugin.join("skills");
    let mut names: Vec<_> = fs::read_dir(&skills)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["craft-audit", "craft-review", "craft-triage"]);
    for name in names {
        assert!(skills.join(name).join("SKILL.md").is_file());
    }
    assert!(!fs::read(plugin.join("launch.md")).unwrap().is_empty());
    assert!(!plugin.join("agents").try_exists().unwrap());
    assert!(plugin.join("craft/skills/rust-review/SKILL.md").is_file());
    assert!(plugin.join("craft/agents/rust-reviewer.md").is_file());
}

#[test]
fn relocated_entries_use_their_own_root_and_cached_version() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path().canonicalize().unwrap();
    let source = parent.join("package");
    let installed = parent.join("installed plugin");
    assert!(package(&checkout(), &source));
    fs::rename(source, &installed).unwrap();
    assert_discovery(&installed);
    let root = installed.join("craft");
    for helper in ["craft-fetch.sh", "craft-fetch-http.sh"] {
        assert!(
            root.join("integrations/shared").join(helper).is_file(),
            "{helper}"
        );
    }

    let home = parent.join("isolated home");
    let cache = home.join(".craft/bin").join(env!("CARGO_PKG_VERSION"));
    fs::create_dir_all(&cache).unwrap();
    common::write_executable(
        &cache.join("craft"),
        "#!/bin/sh\n: > \"$HOME/called\"\nprintf '%s\\0' \"$CRAFT_ROOT\" \"$@\"\n",
    )
    .unwrap();
    // A cache miss must fail offline, even on a machine with curl or wget.
    let bin = tools_only(
        &parent,
        &["sh", "dirname", "uname", "rm", "ln", "mv", "readlink"],
    );
    let run = |args: &[&str]| {
        Command::new("sh")
            .arg(installed.join("run.sh"))
            .args(args)
            .current_dir(&parent)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", &bin)
            .env("CRAFT_ROOT", "wrong")
            .output()
            .unwrap()
    };
    let called = home.join("called");
    for args in [&[][..], &[""], &["reviews"]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert_eq!(
            out.stderr, b"usage: sh run.sh review|triage|audit [flags]\n",
            "{args:?}"
        );
        assert!(!called.try_exists().unwrap(), "{args:?} invoked the binary");
    }
    for (kind, flag) in [
        ("review", "--cwd"),
        ("triage", "--report"),
        ("audit", "--path"),
    ] {
        let out = run(&[kind, flag, "/a path", "--no-recall"]);
        assert!(out.status.success(), "{kind}: {out:?}");
        assert!(called.is_file());
        fs::remove_file(&called).unwrap();
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            format!(
                "{}\0{kind}\0run\0--backend\0agy\0{flag}\0/a path\0--no-recall\0",
                root.display()
            )
        );
    }
}

#[test]
fn shell_diagnostic_failures_preserve_the_missing_copy_error() {
    assert_missing_tool_error("cp");
}

#[test]
fn shell_diagnostic_failures_preserve_the_missing_mkdir_error() {
    assert_missing_tool_error("mkdir");
}

fn assert_missing_tool_error(missing: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tools_only(
        tmp.path(),
        &[
            "dirname", "sed", "mktemp", "mkdir", "cp", "rm", "rmdir", "sh",
        ],
    );
    fs::remove_file(bin.join(missing)).unwrap();
    let run = |cmd: &mut Command| {
        cmd.arg(checkout().join("integrations/agy/package.sh"))
            .arg("out")
            .current_dir(tmp.path())
            .env("PATH", &bin)
            .output()
            .unwrap()
    };
    let control = run(&mut Command::new("sh"));
    assert_eq!(control.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&control.stderr).contains(&format!("{missing}:")));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let broken = run(Command::new("sh").stderr(writer));
    assert_eq!(broken.status.code(), Some(127));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    let full = run(&mut limited_shell(tmp.path()));
    assert_eq!(full.status.code(), Some(127));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
}

#[test]
fn diagnostic_write_errors_do_not_change_publication_or_skip_cleanup() {
    for (tool, status, pipe) in [
        ("mv", 1, false),
        ("rmdir", 0, false),
        ("mv", 1, true),
        ("rmdir", 0, true),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let mut cmd = intercept(tmp.path(), tool, "exit 1");
        if pipe {
            let (reader, writer) = std::io::pipe().unwrap();
            drop(reader);
            cmd.stderr(writer);
        } else {
            cmd.stderr(fs::File::open(tmp.path().join("bin").join(tool)).unwrap());
        }
        assert_eq!(cmd.status().unwrap().code(), Some(status));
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
