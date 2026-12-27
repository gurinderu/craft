#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! The binary run by hand from craft's cache, as docs/cli.md offers it (`~/.craft/current`): no
//! plugin above it. It names the plugin root it needs, takes Claude Code's installed copy of its
//! version, and the resume line it prints, copied as it is, goes on with the run (realm
//! @nick/craft, node #855).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::fixture::{Bench, read, stdout};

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
    let exe = crate::fetched::fetched(&b.path(""));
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
    let exe = crate::fetched::fetched(&b.path(""));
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
    let exe = crate::fetched::fetched(&b.path(""));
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

/// An audit whose saved root became the developer plugin goes on, with no flag, in the installed
/// copy that holds the review, to a verdict, and says it moved; with no such copy it is refused,
/// no agent asked.
#[test]
fn a_resume_leaves_a_saved_root_without_the_review_for_the_installed_copy() {
    let b = Bench::new();
    let exe = crate::fetched::fetched(&b.path(""));
    let root = checkout_plugin();
    let root = root.to_str().unwrap();
    b.expect(&start(&b, &exe, "unjudged", &["--craft-root", root]), 1);
    let saved = crate::moved::developer(&b.path("developer"));
    let file = b.path("run/state.json");
    let mut state = read(&file);
    state["args"]["craftRoot"] = saved.to_str().unwrap().into();
    std::fs::write(&file, state.to_string()).unwrap();
    let asked = b.calls().len();
    let resume = || {
        let mut c = b.command_at(&exe, "codex", "medium");
        c.arg("--run").arg(b.path("run")).output().unwrap()
    };
    let out = resume();
    b.expect(&out, 2);
    assert!(stdout(&out).contains("no craft plugin root is known"));
    assert_eq!(b.calls().len(), asked);
    let copy = crate::moved::installed(&b.path("home"));
    b.expect(&resume(), 0);
    let state = read(&file);
    assert_eq!(state["args"]["craftRoot"], copy.to_str().unwrap());
    let notes = state["notes"].as_array().unwrap();
    let moved = crate::moved::note(&copy, &saved);
    assert!(notes.contains(&moved.into()), "{notes:?}");
}
