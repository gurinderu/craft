#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! The binary run by hand from craft's cache, as README offers it (`~/.craft/current`): no plugin
//! above it. It names the plugin root it needs, takes Claude Code's installed copy of its version,
//! and the resume line it prints, copied as it is, goes on with the run (realm @nick/craft, node
//! #855).
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::fixture::{Bench, read, stdout};

/// The built binary copied to the bench's `cache/bin/9.9.9/craft`, as the fetcher lays it out. A
/// `cp` child makes the copy, so no write handle of this process leaks into another test's child
/// (the reason is in `craft_root.rs`).
fn fetched(b: &Bench) -> PathBuf {
    let bin = b.path("cache/bin/9.9.9/craft");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    let ok = Command::new("cp")
        .arg(env!("CARGO_BIN_EXE_craft"))
        .arg(&bin)
        .status()
        .unwrap();
    assert!(ok.success(), "cp of the built binary");
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

fn checkout_plugin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../integrations/claude-code")
        .canonicalize()
        .unwrap()
}

fn start(b: &Bench, exe: &Path, mode: &str, extra: &[&str]) -> Output {
    b.command_at(exe, "codex", mode)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(extra)
        .output()
        .unwrap()
}

/// The resume line the answer gives, between its backticks.
fn resume_line(said: &str) -> String {
    const AT: &str = "To read what it left: `";
    assert!(said.contains(AT), "{said}");
    let (_, rest) = said.split_once(AT).unwrap();
    rest.split_once('`').unwrap().0.to_owned()
}

#[test]
fn with_no_plugin_known_it_refuses_naming_the_flag_and_the_variable() {
    let b = Bench::new();
    let exe = fetched(&b);
    let out = start(&b, &exe, "ok", &[]);
    b.expect(&out, 2);
    let said = stdout(&out);
    assert!(
        said.contains("no craft plugin root is known")
            && said.contains("--craft-root")
            && said.contains("CRAFT_ROOT"),
        "{said}"
    );
}

#[test]
fn it_takes_claude_codes_installed_copy_of_its_version() {
    let b = Bench::new();
    let exe = fetched(&b);
    let copy = b
        .path("home/.claude/plugins/cache/craft/craft")
        .join(env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(checkout_plugin(), &copy).unwrap();
    b.expect(&start(&b, &exe, "ok", &[]), 0);
}

/// The resume line names the run's own command with the flags that shaped it, not the step
/// protocol's; the report and `finished.json` name the same line; copied as it is, with no
/// `--craft-root`, it goes on in the root the run saved (realm @nick/craft, nodes #855, #856).
#[test]
fn its_resume_line_copied_as_it_is_goes_on_with_the_run() {
    let b = Bench::new();
    let exe = fetched(&b);
    let root = checkout_plugin();
    let root = root.to_str().unwrap();
    let out = start(
        &b,
        &exe,
        "unjudged",
        &["--craft-root", root, "--models", "gpt-x"],
    );
    b.expect(&out, 1);
    let line = resume_line(&stdout(&out));
    let run = b.path("run");
    assert_eq!(
        line,
        format!(
            "craft audit run --backend codex --run '{}' --models 'gpt-x' --host-bin '{}' --concurrency '1'",
            run.display(),
            b.path("host").display()
        )
    );
    assert_eq!(read(&run.join("finished.json"))["resume"], line.as_str());
    let report = std::fs::read_to_string(run.join("report.md")).unwrap();
    assert!(report.contains(&format!("`{line}`")), "{report}");
    assert!(!report.contains("craft audit submit"), "{report}");
    let as_typed = line.replacen("craft ", &format!("'{}' ", exe.display()), 1);
    let mut again = Command::new("sh");
    again.arg("-c").arg(&as_typed);
    b.env(&mut again, "medium");
    let out = again.output().unwrap();
    b.expect(&out, 0);
    assert_eq!(read(&run.join("record.json"))["audit"]["pass"], 2);
    let calls = b.calls();
    let last = calls.last().unwrap();
    assert!(
        last["args"].as_array().unwrap().contains(&"gpt-x".into()),
        "the resume runs the start's model: {last}"
    );
}
