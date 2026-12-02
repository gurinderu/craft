use super::{check, checkout, tells, unreached};
use crate::cli::{FAILED, PASSED};
use crate::scratch::{commit_all, git, put};

/// Every place a host hands its model Markdown from: the trees the OpenCode package reads whole, every skill (the
/// ones OpenCode skips too: Claude Code and Codex ship them) and the pi package's own skills.
const DECLARING: [&str; 7] = [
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

fn off_shape(md: &str, script: &str) -> String {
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

/// A name runs to the first character prose ends a name with — whitespace, a quote, a backtick, a parenthesis, a
/// bracket or an angle bracket — and ends at its last script extension before it: what a character outside
/// `integrations/shared/<name>.mjs`'s class makes of a name is refused, never passed over, whether git tracks the
/// file, it is missing, or a host module imports it.
#[test]
fn a_name_with_a_character_outside_the_direct_class_is_refused() {
    let repo = checkout();
    let root = repo.path();
    put(
        root,
        "integrations/pi/pi-extension.mjs",
        "import './@scope/tool.js'\nimport '../shared/x+y.mjs'\nimport '../shared/a.mjs'\n",
    );
    put(root, "integrations/pi/@scope/tool.js", "");
    put(root, "integrations/shared/x+y.mjs", "");
    put(root, "integrations/shared/a.mjs", "");
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, PASSED, "{}", ran.err);
    for md in DECLARING {
        for script in [
            "integrations/shared/x+y.mjs",
            "integrations/pi/@scope/tool.js",
            "integrations/pi/{a,b}.js",
            "integrations/shared/a~b.mjs",
            "integrations/shared/a,b.mjs",
            "integrations/shared/a.mjs,b.mjs",
            "integrations/pi/x:y.js",
            "integrations/shared/é.mjs",
        ] {
            put(root, md, &tells(script));
            commit_all(root);
            let ran = check(root);
            assert_eq!(ran.code, FAILED, "{md} {script}");
            assert_eq!(ran.err, off_shape(md, script), "{md} {script}");
        }
        git(root, &["rm", "-q", md]);
    }
}

/// The prose around a name is not part of it: a sentence's full stop, a closing parenthesis, a comma, a colon and
/// line, emphasis, quotes, backticks, a link's target and brackets each end the name where its extension does.
#[test]
fn prose_around_a_name_is_not_read_as_part_of_it() {
    let repo = checkout();
    let root = repo.path();
    let direct = "integrations/shared/run-me.mjs";
    put(root, direct, "");
    commit_all(root);
    let md = "skills/any/SKILL.md";
    let forms = [
        "see {}.",
        "(see {})",
        "{}, then",
        "{}; then",
        "at {}:12",
        "run `{}`",
        "[the script]({})",
        "**{}**",
        "'{}'",
        "\"{}\"",
        "<{}>",
        "[{}]",
        "{}!",
        "{}?",
    ];
    for form in forms {
        for (script, refused) in [
            (direct, false),
            ("integrations/pi/x.js", true),
            ("integrations/shared/x+y.mjs", true),
        ] {
            put(root, md, &format!("{}\n", form.replace("{}", script)));
            commit_all(root);
            let ran = check(root);
            if refused {
                assert_eq!(ran.code, FAILED, "{form} {script}");
                assert_eq!(ran.err, off_shape(md, script), "{form} {script}");
            } else {
                assert_eq!(ran.code, PASSED, "{form} {script}: {}", ran.err);
            }
        }
    }
}

/// Only what prose ends a name with ends one: a script named right after a delimiter is a word of its own, not the
/// tail of the name before it; `integrations/` inside a word starts no name; a name runs to its last extension, so a
/// direct script with a script extension inside its name is read whole; and a name at the end of the file is read.
#[test]
fn a_delimiter_ends_a_name_and_a_word_starts_none() {
    let repo = checkout();
    let root = repo.path();
    let direct = "integrations/shared/run-me.mjs";
    put(root, direct, "");
    commit_all(root);
    let md = "skills/any/SKILL.md";
    for c in [
        ' ', '\t', '\n', '"', '\'', '`', '(', ')', '[', ']', '<', '>',
    ] {
        for before in ["integrations/pi/README.md", direct] {
            put(root, md, &format!("{direct}\n{before}{c}x.js\n"));
            commit_all(root);
            let ran = check(root);
            assert_eq!(ran.code, PASSED, "{before}{c:?}: {}", ran.err);
        }
    }
    let inner = "integrations/shared/x.js.mjs";
    put(root, inner, "");
    put(
        root,
        md,
        &format!("{direct} and {inner}, not notintegrations/pi/x.js\n"),
    );
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, PASSED, "{}", ran.err);
    git(root, &["rm", "-q", inner]);
    put(root, md, &format!("run {direct} or integrations/pi/x.js"));
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.err, off_shape(md, "integrations/pi/x.js"));
}
