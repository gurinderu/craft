//! The line-ending rule in each of the eight trees (realm @nick/craft, node #1124): the checkout's own file at the
//! tree's root, and what it is there for, LF in a clone of the branch the tree is committed to.

use std::fs;
use std::path::Path;

use super::output_tests::{files_in, moved_out};
use super::{codex, opencode, run_claude_code, run_codex, run_opencode, tests};
use crate::checks::Run;
use crate::scratch::{self, Ran, commit_all, dir, git, put};
use crate::skills::MANIFEST;

const RULE: &str = ".gitattributes";

/// A materializer and a checkout for it.
struct Host(Run, fn() -> tempfile::TempDir);

const CLAUDE_CODE: Host = Host(run_claude_code, tests::plugins::marked);
const CODEX: Host = Host(run_codex, codex::tests::checkout);
const OPENCODE: Host = Host(run_opencode, opencode::plugin_tests::marked);

/// Every tree: its host, its directory under `--lay`, and the `--plugin` words that lay it and commit it.
const TREES: [(Host, &str, &str, &str); 8] = [
    (CLAUDE_CODE, "claude-code", "", ""),
    (CLAUDE_CODE, "craft-review", "review", "review"),
    (CLAUDE_CODE, "craft-developer", "developer", "developer"),
    (CODEX, "craft-review", "review", "both"),
    (CODEX, "craft-developer", "developer", "both"),
    (OPENCODE, "opencode", "", ""),
    (OPENCODE, "craft-review", "review", "both"),
    (OPENCODE, "craft-developer", "developer", "both"),
];

impl Host {
    /// The materializer over `root` with `args` and `--plugin <word>`, or without it for no word.
    fn ran(&self, root: &Path, args: &[&str], word: &str) -> Ran {
        let plugin = ["--plugin", word];
        let plugin = if word.is_empty() { &[] } else { &plugin[..] };
        scratch::run(self.0, root, &[args, plugin].concat())
    }
}

#[test]
fn every_tree_holds_the_checkouts_own_rule_and_none_is_laid_without_it() {
    for (host, laid, word, _) in &TREES {
        let (r, into) = ((host.1)(), dir());
        let root = r.path();
        let lay = |to: &str| {
            let to = into.path().join(to);
            (
                host.ran(root, &["--lay", to.to_str().unwrap()], word),
                to.join(laid),
            )
        };
        put(root, RULE, "this checkout's own\n");
        let (ran, tree) = lay("held");
        assert_eq!(ran.code, 0, "{}", ran.err);
        let held = fs::read_to_string(tree.join(RULE)).ok();
        let tree = tree.display();
        assert_eq!(held.as_deref(), Some("this checkout's own\n"), "{tree}");

        let _outside = moved_out(root, RULE);
        let (ran, _) = lay("outside");
        assert!(
            ran.err.contains("outside the checkout"),
            "{tree}: {}",
            ran.err
        );
        fs::remove_file(root.join(RULE)).unwrap();
        let (ran, absent) = lay("absent");
        assert_eq!((ran.code, ran.out.as_str()), (1, ""), "{tree}");
        assert!(ran.err.contains(RULE), "{tree}: {}", ran.err);
        assert!(!absent.exists(), "{tree}");
    }
}

#[test]
fn a_clone_with_autocrlf_of_each_committed_tree_keeps_lf_in_its_shell_files() {
    for (host, laid, _, word) in &TREES {
        let (r, to) = ((host.1)(), dir());
        let root = r.path();
        // What may be committed goes by this name (`publishable`), and the two plugins' tag by the version.
        let name = if word.is_empty() {
            "craft"
        } else {
            "craft-review"
        };
        let manifest = format!(
            r#"{{"$schema": "s", "name": "{name}", "version": "1.2.3", "author": {{}}, "license": "MIT"}}"#
        );
        put(root, MANIFEST, &manifest);
        commit_all(root);
        for (key, value) in [("user.name", "t"), ("user.email", "t@t")] {
            git(root, &["config", key, value]);
        }
        let ran = host.ran(root, &["--branch", "b", "--message", "m"], word);
        assert_eq!(ran.code, 0, "{}", ran.err);
        let clone = to.path().join("clone");
        // The setting that writes CRLF, with none of this machine's own attributes beside it.
        let mut args = vec!["clone", "-q", "-b", "b", "-c", "core.autocrlf=true"];
        args.extend(["-c", "core.attributesFile=/dev/null", "."]);
        args.push(clone.to_str().unwrap());
        git(root, &args);
        // Not the tree's: git's template puts sample hooks there, on some machines with the same first line.
        fs::remove_dir_all(clone.join(".git")).unwrap();
        let tree = clone.join(if *word == "both" { laid } else { "" });
        let mut shell = files_in(&tree);
        shell.retain(|(_, text, _)| text.starts_with(b"#!/bin/sh"));
        assert!(!shell.is_empty(), "{laid}: no shell file to look at");
        for (path, text, _) in shell {
            let text = String::from_utf8(text).unwrap();
            assert_eq!(text, "#!/bin/sh\n", "{laid}, --plugin '{word}': {path}");
        }
    }
}
