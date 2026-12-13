//! A dev shell the mutants would start under a path holding a single quote — the probe's in the
//! run directory, the worker's beside the copy — is never started: nix develop fails there and a
//! backtick in the same path then runs as a command (realm @nick/craft, node #942). The mutants
//! are named as not run, with why.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use super::super::{Launch, MutantsSetup, launch};
use super::{MISSED_BIG, cargo, exe, passed, repo, setup};

/// A directory under `at` named `name`, private as the copies' way must be.
fn private(at: &Path, name: &str) -> std::path::PathBuf {
    let dir = at.join(name);
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o700)).unwrap();
    dir
}

#[test]
fn a_dev_shell_under_a_quoted_path_is_never_started_and_the_mutants_say_why() {
    let quoted = "it's`touch pwned`";
    for (in_run, in_scratch, linked) in [
        (true, false, false),
        (false, true, false),
        (true, false, true),
    ] {
        let (top, tmp, bin) = (
            repo(),
            crate::gate::tests::private_tmp::tempdir().unwrap(),
            crate::gate::tests::private_tmp::tempdir().unwrap(),
        );
        let mut run = private(tmp.path(), if in_run { quoted } else { "run" });
        // Named by a plain link: the way the shell starts in is still the quoted one.
        if linked {
            let link = tmp.path().join("plain");
            std::os::unix::fs::symlink(&run, &link).unwrap();
            run = link;
        }
        let scratch = tmp.path().join(if in_scratch { quoted } else { "scratch" });
        let log = bin.path().join("nix.log");
        let nix = bin.path().join("nix");
        let script = format!("#!/bin/sh\necho \"$*\" >> '{}'\nexit 0\n", log.display());
        exe::write_executable(&nix, &script).unwrap();
        let s = MutantsSetup {
            nix: nix.display().to_string(),
            scratch: Some(scratch),
            budget: Duration::from_secs(600),
            ..setup(cargo(bin.path(), MISSED_BIG, 0, 2))
        };
        let files = ["src/lib.rs".to_owned()];
        let (m, lines) = launch(&Launch {
            run_dir: &run,
            top: top.path(),
            since: crate::git::Since::MergeBase("main"),
            rust_files: &files,
            other_profiles: false,
            gate: &passed(true),
            setup: Ok(&s),
            cancel: &crate::cancel::Cancel::default(),
        });
        let line = lines.join(" | ");
        assert!(!m.running(), "{in_run}/{in_scratch}/{linked}: {line}");
        assert!(
            line.contains("did not run") && line.contains("single quote"),
            "{in_run}/{in_scratch}/{linked}: {line}"
        );
        assert!(
            !log.exists(),
            "{in_run}/{in_scratch}/{linked}: no dev shell was started: {:?}",
            std::fs::read_to_string(&log)
        );
    }
}

/// Cargo outside a dev shell starts there as it always did: no shell reads that path.
#[test]
fn cargo_outside_a_dev_shell_is_not_refused_a_quoted_path() {
    let (top, tmp, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let run = private(tmp.path(), "it's");
    let s = MutantsSetup {
        scratch: Some(tmp.path().join("it's scratch")),
        ..setup(cargo(bin.path(), MISSED_BIG, 0, 2))
    };
    let files = ["src/lib.rs".to_owned()];
    let (_, lines) = launch(&Launch {
        run_dir: &run,
        top: top.path(),
        since: crate::git::Since::MergeBase("main"),
        rust_files: &files,
        other_profiles: false,
        gate: &passed(false),
        setup: Ok(&s),
        cancel: &crate::cancel::Cancel::default(),
    });
    let line = lines.join(" | ");
    assert!(!line.contains("single quote"), "{line}");
}
