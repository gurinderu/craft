//! How a name is read from a host's Markdown: where it starts, where it ends, and what prose around it is not.

use super::markdown::{DECLARING, off_shape};
use super::{check, checkout, tells};
use crate::cli::{FAILED, PASSED};
use crate::scratch::{commit_all, git, put};

fn joined(md: &str, script: &str) -> String {
    format!(
        "check-js-scope: {md} tells a host to run {script} joined to an underscore, as `_` emphasis joins it, where the OpenCode package does not read it: set the name apart from the underscore, as in backticks\n"
    )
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

/// An underscore starts and ends a name as any character but an ASCII letter or digit does: underscore emphasis,
/// single or double, and a name joined to a word by an underscore are read. A direct script read there is one the
/// OpenCode package, which reads a name only at a word boundary, does not carry, so it is refused as joined to an
/// underscore; any other script is refused as off the direct shape; a file that is no script stays prose.
#[test]
fn an_underscore_starts_and_ends_a_name() {
    let repo = checkout();
    let root = repo.path();
    let direct = "integrations/shared/run-me.mjs";
    put(root, direct, "");
    put(
        root,
        "integrations/pi/pi-extension.mjs",
        "import '../shared/run-me.mjs'\n",
    );
    commit_all(root);
    for md in DECLARING {
        for form in ["_{}_", "__{}__", "x_{}", "{}_x"] {
            for script in [
                direct,
                "integrations/pi/x.js",
                "integrations/shared/x+y.mjs",
            ] {
                put(root, md, &format!("{}\n", form.replace("{}", script)));
                commit_all(root);
                let ran = check(root);
                assert_eq!(ran.code, FAILED, "{md} {form} {script}");
                let expected = if script == direct {
                    joined(md, script)
                } else {
                    off_shape(md, script)
                };
                assert_eq!(ran.err, expected, "{md} {form} {script}");
            }
            put(
                root,
                md,
                &form.replace("{}", "integrations/shared/dup-ceiling.json"),
            );
            commit_all(root);
            let ran = check(root);
            assert_eq!(ran.code, PASSED, "{md} {form}: {}", ran.err);
        }
        put(root, md, &format!("_{direct}_ and {direct}\n"));
        commit_all(root);
        let ran = check(root);
        assert_eq!(ran.code, PASSED, "{md}, named apart too: {}", ran.err);
        git(root, &["rm", "-q", md]);
    }
}

/// Only what prose ends a name with ends one: a script named right after a delimiter is a word of its own, not the
/// tail of the name before it; `integrations/` after an ASCII letter or digit starts no name, nor does an extension
/// before one end it; a name runs to its last extension, so a direct script with a script extension inside its name
/// is read whole; and a name at the end of the file is read.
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
        &format!(
            "{direct} and {inner}, not notintegrations/pi/x.js, x2integrations/pi/x.js, integrations/pi/x.js2 or integrations/pi/x.jsx2\n"
        ),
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

/// The reader's stated limit: a name holding a delimiter is read only up to it, and passes when that part ends in
/// no script extension — prose cannot tell a name with a space, a quote, a parenthesis, a bracket or an angle
/// bracket from a name followed by a word.
#[test]
fn a_name_holding_a_delimiter_is_read_only_up_to_it() {
    let repo = checkout();
    let root = repo.path();
    let md = "skills/any/SKILL.md";
    for script in [
        "integrations/pi/a(b).js",
        "integrations/pi/my tool.js",
        "integrations/pi/a[b].js",
        "integrations/pi/a<b>.js",
        "integrations/pi/a'b'.js",
        "integrations/pi/a\"b\".js",
        "integrations/pi/a`b`.js",
    ] {
        put(root, md, &tells(script));
        commit_all(root);
        let ran = check(root);
        assert_eq!(ran.code, PASSED, "{script}: {}", ran.err);
    }
    put(root, md, &tells("integrations/pi/x.js(b).js"));
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.err, off_shape(md, "integrations/pi/x.js"));
}
