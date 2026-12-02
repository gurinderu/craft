use super::{check, checkout, tells, unreached};
use crate::cli::{FAILED, PASSED};
use crate::scratch::{commit_all, git, put};

/// Every place a host hands its model Markdown from: the trees the OpenCode package reads whole, every skill (the
/// ones OpenCode skips too: Claude Code and Codex ship them) and the pi package's own skills.
pub(super) const DECLARING: [&str; 7] = [
    "content/prompts/x.md",
    "integrations/opencode/agents/x.md",
    "integrations/opencode/commands/x.md",
    "integrations/claude-code/agents/x.md",
    "skills/any/references/x.md",
    "skills/develop/SKILL.md",
    "integrations/pi/skills/craft-review/SKILL.md",
];

/// A script a host's Markdown names is a root: the host runs it, so it needs no importer, and a module that only the
/// Markdown outside those places names is still unreached.
#[test]
fn a_script_a_host_markdown_names_is_a_root() {
    let repo = checkout();
    let root = repo.path();
    let script = "integrations/shared/run-me.mjs";
    put(root, script, "import './by-it.mjs'\n");
    put(root, "integrations/shared/by-it.mjs", "");
    for md in [
        "AGENTS.md",
        "docs/x.md",
        "integrations/pi/README.md",
        "skillset/x.md",
        "contents/x.md",
        "integrations/pi/skillset/x.md",
    ] {
        put(root, md, &tells(script));
    }
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, FAILED);
    assert_eq!(
        ran.err,
        format!(
            "{}\n{}\n",
            unreached("integrations/shared/by-it.mjs"),
            unreached(script)
        )
    );
    for md in DECLARING {
        put(root, md, &tells(script));
        commit_all(root);
        let ran = check(root);
        assert_eq!(ran.code, PASSED, "{md}: {}", ran.err);
        git(root, &["rm", "-q", md]);
        assert_eq!(check(root).code, FAILED, "{md}");
    }
}

/// A host runs what its Markdown names: a development tool, a test or a file git does not track there is refused,
/// naming the Markdown and the script. Untracked is git's word, not the disk's: a script on disk that git does not
/// track is refused as one that is not there.
#[test]
fn a_script_a_host_markdown_names_may_not_be_an_exception_a_test_or_missing() {
    let repo = checkout();
    let root = repo.path();
    put(root, "integrations/shared/yes.test.mjs", "");
    let untracked = "integrations/shared/untracked.mjs";
    put(root, untracked, "");
    commit_all(root);
    for md in DECLARING {
        for (script, why) in [
            (
                "integrations/shared/quality-delta.mjs",
                "which no host module may load",
            ),
            (
                "integrations/shared/yes.test.mjs",
                "which no host module may load",
            ),
            (
                "integrations/shared/missing.mjs",
                "which git does not track",
            ),
            (untracked, "which git does not track"),
        ] {
            put(root, md, &tells(script));
            commit_all(root);
            if script == untracked {
                git(root, &["rm", "-q", "--cached", untracked]);
                assert!(root.join(untracked).is_file(), "{untracked} stays on disk");
            }
            let ran = check(root);
            assert_eq!(ran.code, FAILED, "{md} {script}");
            assert!(
                ran.err.starts_with(&format!(
                    "check-js-scope: {md} tells a host to run {script}, {why}"
                )),
                "{md} {script}: {}",
                ran.err
            );
            assert_eq!(ran.err.lines().count(), 1, "{md} {script}: {}", ran.err);
        }
        git(root, &["rm", "-q", md]);
        assert_eq!(check(root).code, PASSED, "{md}");
    }
}

pub(super) fn off_shape(md: &str, script: &str) -> String {
    format!(
        "check-js-scope: {md} tells a host to run {script}, which is no direct integrations/shared/*.mjs script: a host may be told to run only such a script, the only shape the OpenCode package roots from Markdown\n"
    )
}

/// A script a host's Markdown names outside `integrations/shared/<name>.mjs` is neither rooted nor carried by the
/// OpenCode package, so it is refused, tracked or not, a tool or a root alike; a name of a file that is no script
/// is prose, not an instruction to run it. A direct name inside a longer one is still read and rooted.
#[test]
fn a_host_markdown_may_name_no_script_outside_the_direct_shared_shape() {
    let repo = checkout();
    let root = repo.path();
    put(
        root,
        "docs/x.md",
        &tells("integrations/claude-code/workflows/review.js"),
    );
    commit_all(root);
    assert_eq!(check(root).code, PASSED, "Markdown no host reads");
    let nested = "integrations/claude-code/integrations/shared/x.mjs";
    for md in DECLARING {
        for script in [
            "integrations/shared/config/vitest.config.mjs",
            "integrations/claude-code/workflows/review.js",
            "integrations/shared/fixtures/semgrep/child-process-cjs.js",
            "integrations/pi/pi-extension.mjs",
            "integrations/opencode/plugin/a.ts",
            "integrations/shared/nested/gone.cjs",
            "integrations/shared/x.mts",
            "integrations/shared/x.mjsx",
            "integrations/shared/.mjs",
            nested,
        ] {
            put(root, md, &tells(script));
            commit_all(root);
            let ran = check(root);
            assert_eq!(ran.code, FAILED, "{md} {script}");
            let mut expected = off_shape(md, script);
            if script == nested {
                expected.push_str(&format!(
                    "check-js-scope: {md} tells a host to run integrations/shared/x.mjs, which git does not track\n"
                ));
            }
            assert_eq!(ran.err, expected, "{md} {script}");
        }
        put(
            root,
            md,
            "integrations/shared/dup-ceiling.json, integrations/shared/craft-cli.sh and integrations/pi/README.md\n",
        );
        commit_all(root);
        let ran = check(root);
        assert_eq!(ran.code, PASSED, "{md}: {}", ran.err);
        git(root, &["rm", "-q", md]);
    }
    let md = "integrations/opencode/commands/x.md";
    let (config, engine) = (
        "integrations/shared/config/vitest.config.mjs",
        "integrations/claude-code/workflows/review.js",
    );
    put(root, md, &format!("{}{}", tells(engine), tells(config)));
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, FAILED);
    assert_eq!(
        ran.err,
        format!("{}{}", off_shape(md, engine), off_shape(md, config))
    );
}
