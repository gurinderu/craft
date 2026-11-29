//! The checkout's inputs — the scripts' and agents' directories, the manifest the stamps are held to — and the one
//! keyword the wrapper drops.

use super::super::unexport_meta;
use super::{MANIFEST, WF, check, tree};
use crate::scratch::{dir, put};

#[test]
fn a_manifest_without_a_version_or_unreadable_fails_the_stamps() {
    for (manifest, said) in [
        (r#"{"name": "craft"}"#, "has no version"),
        ("{", "EOF while parsing"),
    ] {
        let r = check(tree(&[(MANIFEST, Some(manifest))]).path());
        assert_eq!(r.code, 1);
        assert!(
            r.err.starts_with(&format!("FAIL  {MANIFEST} :: ")) && r.err.contains(said),
            "{}",
            r.err
        );
    }
}

#[test]
fn only_the_first_line_leading_export_of_meta_loses_its_keyword() {
    assert_eq!(
        unexport_meta("export const meta = 1", "const meta"),
        "const meta = 1"
    );
    assert_eq!(
        unexport_meta(
            "'export const meta'\nexport const meta = 1\nexport const meta",
            "const meta"
        ),
        "'export const meta'\nconst meta = 1\nexport const meta"
    );
    assert_eq!(unexport_meta("a\rexport const meta", "X"), "a\rX");
    assert_eq!(
        unexport_meta("a\u{2028}export const meta", "X"),
        "a\u{2028}X"
    );
    assert_eq!(
        unexport_meta(" export const meta", "X"),
        " export const meta"
    );
    assert_eq!(unexport_meta("none", "X"), "none");
}

#[test]
fn a_missing_scripts_directory_is_the_empty_misconfiguration_and_an_unreadable_one_fails_as_unreadable()
 {
    let d = dir();
    put(
        d.path(),
        MANIFEST,
        r#"{"name": "craft", "version": "1.0.0"}"#,
    );
    let missing = check(d.path());
    assert!(
        missing.out.starts_with("\n0/0 workflow scripts parse\n"),
        "{}",
        missing.out
    );
    assert!(
        missing.err.contains(":: no .js scripts found"),
        "{}",
        missing.err
    );
    put(d.path(), WF, "a file where the directory belongs\n");
    let unreadable = check(d.path());
    assert_eq!(unreadable.code, 1);
    assert!(
        unreadable
            .err
            .starts_with("FAIL  integrations/claude-code/workflows/ :: cannot be read: "),
        "{}",
        unreadable.err
    );
    assert_eq!(unreadable.out, "");
}

#[test]
fn a_missing_agents_directory_names_no_agent_and_an_unreadable_one_fails_the_launch_names() {
    let agents = "integrations/claude-code/agents";
    let d = tree(&[]);
    assert_eq!(check(d.path()).code, 0, "no agent site needs an agent");
    put(d.path(), agents, "a file where the directory belongs\n");
    let r = check(d.path());
    assert_eq!(r.code, 1);
    assert!(
        r.err.contains(
            "FAIL  integrations/claude-code/workflows/ :: cannot be read for the launch names: "
        ),
        "{}",
        r.err
    );
}
