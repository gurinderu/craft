//! One check over several profiles' parts carries one memory block over all their files (realm
//! @nick/craft, nodes #845, #874).

use super::super::{merged_lens_prompt, merged_memory_shown};
use super::tests::plan;
use crate::memory::{RecordKind, Slot, SlotRecord};
use crate::profile::Profile;
use crate::prompts::{LensIn, PromptContext};
use crate::units::Slice;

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

/// Six records over `src/a.rs` and six over `web/app.ts`, the newest last.
fn twelve() -> PromptContext {
    let records = (0..6)
        .flat_map(|i| {
            let when = format!("2026-01-{:02}", 10 + i);
            [
                record(&format!("rs{i}"), "src/a.rs", &when),
                record(&format!("web{i}"), "web/app.ts", &when),
            ]
        })
        .collect();
    PromptContext {
        memory: Slot { records },
        ..PromptContext::fixture("/work/repo", "main")
    }
}

/// The ids the memory block of `prompt` shows.
fn begun(prompt: &str) -> Vec<String> {
    prompt
        .lines()
        .filter_map(|l| l.strip_prefix("BEGIN RECORD "))
        .filter_map(|r| r.split(' ').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn what_a_check_is_said_to_have_shown_is_what_its_prompt_shows() {
    let ctx = twelve();
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let plan = plan();
    let (rs, gs) = (rust.pathspec(&[]), general.pathspec(&["web/app.ts".into()]));
    let at = |profile, lens, pathspec| LensIn {
        profile,
        lens,
        plan: &plan,
        pathspec,
        prior: "none yet",
    };
    let (rs_slice, web_slice) = (
        Slice::loose("src".into(), vec!["src/a.rs".into()]),
        Slice::loose("web".into(), vec!["web/app.ts".into()]),
    );
    let both = [at(&rust, "errors", &rs), at(&general, "errors", &gs)];
    let shapes: Vec<(&[LensIn<'_>], Option<Vec<&Slice>>)> = vec![
        (&both, None),
        (&both[..1], None),
        (&both[..1], Some(vec![&rs_slice])),
        (&both[1..], Some(vec![&web_slice])),
        (&both, Some(vec![&rs_slice, &web_slice])),
    ];
    for (members, slices) in shapes {
        let prompt = merged_lens_prompt(&ctx, members, slices.as_deref()).unwrap();
        let shown = merged_memory_shown(&ctx, members, slices.as_deref()).unwrap();
        assert!(!shown.is_empty(), "{prompt}");
        assert_eq!(shown, begun(&prompt), "{prompt}");
    }
    // The merged check withholds four; one slice is never shown another's records.
    let merged = merged_memory_shown(&ctx, &both, None).unwrap();
    assert_eq!(merged.len(), 8, "{merged:?}");
    let web = merged_memory_shown(&ctx, &both[1..], Some(&[&web_slice])).unwrap();
    assert!(web.iter().all(|id| id.starts_with("web")), "{web:?}");
    // A lens whose prompt carries no block shows none.
    for lens in ["complexity", "negative-space"] {
        let one = [at(&general, lens, &gs)];
        assert!(
            merged_memory_shown(&ctx, &one, None).unwrap().is_empty(),
            "{lens}"
        );
    }
}
