//! The check as `cargo xtask check-delivery-parity` runs it, over scratch checkouts and the real one.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::tables::{PORT_ONLY_BY_DESIGN, REAL, REQUIREMENTS, Tables, UNPAIRED_BY_DESIGN};
use super::super::{run, run_with};
use crate::scratch::{self, Ran, dir, put};

const ROOT: &str = "integrations/claude-code/agents";
const PORT: &str = "integrations/opencode/agents";
const BODY: &str = "Verdicts: **Approve** / **Block**, or `INCOMPLETE (not run)`.\n";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One root-only file per excused agent and one OpenCode-only file per OpenCode-only excuse: every excused name
/// present, none unexcused, so a run over it reaches its summary.
fn derived(root: &Path) {
    assert!(
        !UNPAIRED_BY_DESIGN.is_empty(),
        "rebuild this fixture to write one paired agent instead"
    );
    for (name, _) in UNPAIRED_BY_DESIGN {
        put(root, &format!("{ROOT}/{name}.md"), BODY);
    }
    for (name, _) in PORT_ONLY_BY_DESIGN {
        put(root, &format!("{PORT}/{name}.md"), "One task, read-only.\n");
    }
}

fn run_tables(root: &Path, tables: &Tables<'_>) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_with(root, tables, &mut out, &mut err).unwrap();
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

#[test]
fn an_empty_agents_directory_fails_by_its_own_guard_and_a_derived_one_passes_with_its_summary() {
    let d = dir();
    fs::create_dir_all(d.path().join(ROOT)).unwrap();
    fs::create_dir_all(d.path().join(PORT)).unwrap();
    let empty = scratch::run(run, d.path(), &[]);
    assert_eq!(empty.code, 1);
    assert_eq!(
        empty.err,
        "FAIL  integrations/claude-code/agents/ :: no agent files found — the checker would pass vacuously\n"
    );
    assert_eq!(empty.out, "");
    derived(d.path());
    let ok = scratch::run(run, d.path(), &[]);
    assert_eq!((ok.code, ok.err.as_str()), (0, ""));
    let summary = format!(
        "compared 0 agent pair(s) across {} Claude Code and {} OpenCode agents, over {} requirement group(s)\n\nall clean\n",
        UNPAIRED_BY_DESIGN.len(),
        PORT_ONLY_BY_DESIGN.len(),
        REQUIREMENTS.len()
    );
    assert_eq!(ok.out, summary);
}

#[test]
fn a_malformed_table_claims_no_comparison_and_names_the_entry() {
    let d = dir();
    derived(d.path());
    let broken = Tables {
        exemptions: &[("ghost", &[])],
        ..REAL
    };
    let r = run_tables(d.path(), &broken);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .starts_with("FAIL  delivery parity :: REQUIREMENT_EXEMPTIONS entry \"ghost\""),
        "{}",
        r.err
    );
    assert_eq!(
        r.out,
        "configuration malformed — nothing compared\n\n1 problem(s)\n"
    );
}

#[test]
fn a_real_copy_passes_and_fails_once_an_agent_ships_for_one_delivery_only() {
    let d = dir();
    for sub in [ROOT, PORT] {
        for entry in fs::read_dir(repo().join(sub)).unwrap() {
            let entry = entry.unwrap();
            fs::create_dir_all(d.path().join(sub)).unwrap();
            fs::copy(entry.path(), d.path().join(sub).join(entry.file_name())).unwrap();
        }
    }
    let clean = scratch::run(run, d.path(), &[]);
    assert_eq!(clean.code, 0, "{}", clean.err);
    fs::remove_file(d.path().join(PORT).join("rust-miri.md")).unwrap();
    let r = scratch::run(run, d.path(), &[]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains("integrations/claude-code/agents/rust-miri.md ships only for Claude Code"),
        "{}",
        r.err
    );
    assert!(r.out.ends_with("\n1 problem(s)\n"), "{}", r.out);
}

#[test]
fn no_claude_code_agents_at_all_fails_and_says_nothing_on_stdout() {
    let d = dir();
    put(d.path(), &format!("{PORT}/rust-miri.md"), BODY);
    let r = scratch::run(run, d.path(), &[]);
    assert_eq!((r.code, r.out.as_str()), (1, ""));
}

#[test]
fn an_unreadable_agents_directory_fails_naming_it() {
    let d = dir();
    put(d.path(), ROOT, "a file where the directory belongs\n");
    let r = scratch::run(run, d.path(), &[]);
    assert_eq!(r.code, 1);
    assert!(
        r.err.starts_with("FAIL  could not read ") && r.err.contains(ROOT),
        "{}",
        r.err
    );
}
