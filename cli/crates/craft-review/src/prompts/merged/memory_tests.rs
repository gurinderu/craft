//! One check over several profiles' parts carries one memory block over all their files (realm
//! @nick/craft, nodes #845, #874).

use super::super::merged_lens_prompt;
use super::tests::plan;
use crate::memory::{RecordKind, Slot, SlotRecord};
use crate::profile::Profile;
use crate::prompts::{LensIn, PromptContext};

/// A decision `id` over `file`, dated `when`.
fn record(id: &str, file: &str, when: &str) -> SlotRecord {
    SlotRecord {
        id: id.into(),
        kind: RecordKind::Decision,
        scope: file.into(),
        when: when.into(),
        files: vec![file.into()],
        ..SlotRecord::default()
    }
}

#[test]
fn a_merged_check_carries_one_block_over_its_members_files_capped_as_one() {
    // Six records over the Rust files, six over the others: twelve, of which one block shows eight.
    let records = (0..6)
        .flat_map(|i| {
            let when = format!("2026-01-{:02}", 10 + i);
            [
                record(&format!("rs{i}"), "src/a.rs", &when),
                record(&format!("web{i}"), "web/app.ts", &when),
            ]
        })
        .collect();
    let ctx = PromptContext {
        memory: Slot { records },
        ..PromptContext::fixture("/work/repo", "main")
    };
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let plan = plan();
    let (rs, gs) = (rust.pathspec(&[]), general.pathspec(&["web/app.ts".into()]));
    let at = |profile, pathspec| LensIn {
        profile,
        lens: "errors",
        plan: &plan,
        pathspec,
        prior: "none yet",
    };
    let p = merged_lens_prompt(&ctx, &[at(&rust, &rs), at(&general, &gs)], None).unwrap();
    assert_eq!(p.matches("PROJECT MEMORY:").count(), 1, "{p}");
    assert_eq!(p.matches("SET-ASIDE (required field").count(), 1, "{p}");
    let shown = p.lines().filter(|l| l.starts_with("BEGIN RECORD")).count();
    assert_eq!(shown, 8, "{p}");
    assert!(p.contains("4 more record(s) in your slice withheld"), "{p}");
    assert!(
        p.contains("BEGIN RECORD rs5 ") && p.contains("BEGIN RECORD web5 "),
        "{p}"
    );
    assert!(!p.contains("For the Rust files: \nPROJECT MEMORY"), "{p}");
}
