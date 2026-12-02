//! The workflow check over a whole small checkout: a clean tree passes with every check's ok line, and each check's
//! failure alone fails it — also beside a script that does not parse, so no count cancels another.

use std::path::Path;

use super::{NAME, run};
use crate::scratch::{self, dir, put};

mod agents;
mod edges;
mod launch;
mod manifest;
mod shapes;
mod syntax;
mod version;
mod version_js;

/// The phrase in the string comes first: only the line-leading `export` is the wrapper's to strip.
const A_JS: &str = "const note = 'see export const meta'\nexport const meta = { name: 'a' }\nconst CRAFT_VERSION = '1.0.0'\nreturn workflow('craft:a', { note, v: CRAFT_VERSION })\n";
const B_JS: &str = "export const meta = { name: 'b' }\nconst CRAFT_VERSION = '1.0.0'\nreturn workflow('craft:b')\n";
const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";
const WF: &str = "integrations/claude-code/workflows";

/// The clean checkout with `changes` applied, `None` dropping a file.
fn tree(changes: &[(&str, Option<&str>)]) -> tempfile::TempDir {
    let d = dir();
    let clean = [
        (
            MANIFEST.to_owned(),
            Some(r#"{"name": "craft", "version": "1.0.0"}"#),
        ),
        (format!("{WF}/a.js"), Some(A_JS)),
        (format!("{WF}/b.js"), Some(B_JS)),
        (format!("{WF}/README.md"), Some("not an engine\n")),
    ];
    for (rel, body) in clean
        .iter()
        .map(|(r, b)| (r.as_str(), *b))
        .chain(changes.iter().copied())
    {
        let path = d.path().join(rel);
        match body {
            Some(body) => put(d.path(), rel, body),
            None => std::fs::remove_file(path).unwrap(),
        }
    }
    d
}

fn check(root: &Path) -> scratch::Ran {
    scratch::run(run, root, &[])
}

#[test]
fn a_clean_checkout_passes_every_check_printing_its_ok_line_in_order() {
    let d = tree(&[]);
    let r = check(d.path());
    assert_eq!(r.err, "");
    let lines = [
        "ok    a.js",
        "ok    b.js",
        "",
        "2/2 workflow scripts parse",
        "ok    a.js CRAFT_VERSION 1.0.0 matches the manifest",
        "ok    b.js CRAFT_VERSION 1.0.0 matches the manifest",
        "ok    2 launch site(s) name the harness's prefixed id",
    ];
    assert_eq!(r.out, format!("{}\n", lines.join("\n")));
    assert_eq!(r.code, 0);
}

#[test]
fn an_empty_workflows_directory_fails_as_a_misconfiguration() {
    let a = format!("{WF}/a.js");
    let b = format!("{WF}/b.js");
    let d = tree(&[(&a, None), (&b, None)]);
    let r = check(d.path());
    assert_eq!(r.code, 1);
    assert!(
        r.out.starts_with("\n0/0 workflow scripts parse\n"),
        "{}",
        r.out
    );
    let first = r.err.lines().next().unwrap();
    assert_eq!(
        first,
        "FAIL  integrations/claude-code/workflows/ :: no .js scripts found — nothing was checked (this is a misconfiguration, not a pass)"
    );
    assert!(
        r.err.contains("no launch site found in any engine"),
        "{}",
        r.err
    );
}

#[test]
fn each_check_fails_the_run_alone_and_beside_a_script_that_does_not_parse() {
    let a = format!("{WF}/a.js");
    let b = format!("{WF}/b.js");
    let c = format!("{WF}/c.js");
    let stamp_off = A_JS.replace("'1.0.0'", "'0.9.0'");
    let unstamped = B_JS.replace("const CRAFT_VERSION = '1.0.0'\n", "");
    let unprefixed = B_JS.replace("'craft:b'", "'b'");
    let cases = [
        (
            a.as_str(),
            stamp_off.as_str(),
            "FAIL  a.js :: CRAFT_VERSION '0.9.0' != plugin.json version '1.0.0'\n",
            "ok    a.js CRAFT_VERSION",
        ),
        (
            b.as_str(),
            unstamped.as_str(),
            "FAIL  b.js :: carries no CRAFT_VERSION stamp, which every shipped engine must (expected `const CRAFT_VERSION = '1.0.0' // x-release-please-version`)\n",
            "ok    b.js CRAFT_VERSION",
        ),
        (
            b.as_str(),
            unprefixed.as_str(),
            "FAIL  b.js:3 :: workflow('b') launches without the `craft:` prefix — the installed plugin registers engines only as craft:<name>\n",
            "launch site(s)",
        ),
    ];
    for (file, body, said, lost) in cases {
        let alone = check(tree(&[(file, Some(body))]).path());
        assert_eq!((alone.code, alone.err.as_str()), (1, said));
        assert!(!alone.out.contains(lost), "{}", alone.out);
        let both = check(tree(&[(file, Some(body)), (&c, Some("function (\n"))]).path());
        assert_eq!(both.code, 1);
        assert!(
            both.out.contains("\n2/3 workflow scripts parse\n"),
            "{}",
            both.out
        );
        assert!(both.err.starts_with("FAIL  c.js :: "), "{}", both.err);
        assert!(both.err.contains(said), "{}", both.err);
    }
}

#[test]
fn the_real_checkout_passes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let r = check(&root);
    assert_eq!((r.code, r.err.as_str()), (0, ""));
    assert!(
        scratch::run(run, &root, &["x"])
            .err
            .starts_with(&format!("{NAME}: "))
    );
}
