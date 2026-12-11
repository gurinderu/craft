use crate::git::Diff;
use crate::git::across::Across;

fn diff(across: Option<Across>) -> Diff {
    Diff {
        base: "abc".into(),
        merge_base: "abc".into(),
        head: "def".into(),
        dirty: false,
        worktree: String::new(),
        files: vec!["util.rs".into()],
        stat: String::new(),
        log: String::new(),
        across,
    }
}

fn across() -> Across {
    Across {
        merge: "m".repeat(40),
        parent: "p".repeat(40),
        ..Across::default()
    }
}

#[test]
fn a_run_read_whole_says_nothing_of_a_delta_base() {
    assert_eq!(super::paragraph(&diff(None)), "");
}

#[test]
fn a_synthetic_base_is_named_with_its_conflicts_and_seams() {
    let a = Across {
        synthetic: "s".repeat(40),
        conflicted: vec!["c.rs".into()],
        seams: vec!["util.rs".into()],
        ..across()
    };
    let said = super::paragraph(&diff(Some(a)));
    let (s, p) = ("s".repeat(40), "p".repeat(40));
    assert!(said.starts_with(&format!("Delta base: the synthetic commit `{s}`, the reviewed `abc` with `{p}` merged in (merged by `mmmmmmmmmmmm`)")), "{said}");
    assert!(said.contains("Conflicted in that merge, kept with their markers, so the branch's resolution was reviewed: `c.rs`."), "{said}");
    assert!(said.contains(&format!("Seam files, changed by both the branch and the merged side, whose change the lenses read as context only: `util.rs` (`git diff 'abc...{p}' -- 'util.rs'`).")), "{said}");
    assert!(said.ends_with(".\n\n"), "{said}");
}

#[test]
fn an_old_git_says_the_delta_holds_the_merged_commits() {
    let a = Across {
        fallback:
            "`git merge-tree --write-tree` failed (it needs git 2.38 or later; exit 129): usage"
                .into(),
        ..across()
    };
    let said = super::paragraph(&diff(Some(a)));
    assert!(
        said.contains(
            "not taken out (`git merge-tree --write-tree` failed (it needs git 2.38 or later"
        ),
        "{said}"
    );
    assert!(
        said.contains("the delta includes every commit that merge brought"),
        "{said}"
    );
}

#[test]
fn a_synthetic_base_found_with_no_trunk_says_the_trunk_was_unknown() {
    let unknown = Across {
        synthetic: "s".repeat(40),
        ..across()
    };
    let said = super::paragraph(&diff(Some(unknown.clone())));
    assert!(said.contains("Origin's default branch could not be found, so the merged parent was taken as the trunk's because the reviewed commit is not its ancestor: a branch of the branch's own forked before the review would be taken out the same way."), "{said}");
    let known = Across {
        trunk: "origin/main".into(),
        ..unknown
    };
    let said = super::paragraph(&diff(Some(known)));
    assert!(!said.contains("could not be found"), "{said}");
    assert!(
        said.contains(&format!("`{}` (found on `origin/main`)", "p".repeat(40))),
        "{said}"
    );
}
