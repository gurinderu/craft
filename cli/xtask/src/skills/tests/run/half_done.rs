//! A rename of the plugin done half way (realm @nick/craft, #1097), told over a copy of this checkout: with everything
//! else renamed, a name left behind in any class of shipped text is refused; while the manifest says `craft`, a name
//! already renamed is. A prefix with no literal name after it is not read yet.
#![cfg(unix)]

use std::fs;
use std::path::Path;

use super::super::super::exceptions::EXCEPTIONS;
use super::super::super::run;
use super::prefixes::{MANIFEST, problems, switched};
use super::{SHIPPED, append, copy_of};
use crate::cli::PASSED;
use crate::scratch::{put, run as check};

const BINARY: &str = " (the binary's non-test code)";
const HOST: &str = " (shipped host code)";

/// One text of each class a name is read from: its file, what its line in the report adds to that, and a name of the
/// old prefix, the file's own where it holds one.
const PLACES: [(&str, &str, &str); 22] = [
    ("skills/craft/claude-code.md", "", "craft:review-init"),
    ("integrations/claude-code/src/review.js", "", "craft:audit"),
    (
        "integrations/claude-code/agents/rust-miri.md",
        "",
        "craft:rust-miri",
    ),
    ("content/prompts/memory-recall.md", "", "craft:memory"),
    (
        "content/prompts/lens-briefs/general-compat.md",
        "",
        "craft:compatibility",
    ),
    (
        "integrations/opencode/agents/rust-miri.md",
        "",
        "craft:memory",
    ),
    ("integrations/opencode/commands/audit.md", "", "craft:audit"),
    (
        "integrations/opencode/skills/craft/SKILL.md",
        "",
        "craft:retro",
    ),
    ("integrations/opencode/install.sh", "", "craft:review"),
    ("integrations/agy/launch.md", "", "craft:review"),
    ("integrations/agy/package.sh", "", "craft:review"),
    ("integrations/agy/README.md", "", "craft:review"),
    (
        "integrations/agy/skills/craft-review/SKILL.md",
        "",
        "craft:review",
    ),
    ("integrations/pi/README.md", "", "craft:review"),
    ("integrations/pi/skills/craft/SKILL.md", "", "craft:memory"),
    (
        "integrations/pi/skills/craft-review/SKILL.md",
        "",
        "craft:review",
    ),
    (
        "cli/crates/craft-step/src/claude/plan.rs",
        BINARY,
        "craft:rust-miri",
    ),
    ("cli/bin/craft/src/main.rs", BINARY, "craft:retro"),
    (
        "integrations/shared/service-agent.mjs",
        HOST,
        "craft:engine-service",
    ),
    ("integrations/opencode/plugin/tools.ts", HOST, "craft:audit"),
    ("integrations/pi/run-tool.mjs", HOST, "craft:review"),
    ("integrations/shared/pr-reply-hook.sh", HOST, "craft:review"),
];

/// Appends `text` to `rel` where that file's reader takes it: a string of a Rust file, else a comment or prose.
fn plant(root: &Path, rel: &str, text: &str) {
    let line = match rel.rsplit_once('.').map_or("", |(_, ext)| ext) {
        "rs" => format!("\npub const PLANTED: &str = \"{text}\";\n"),
        "md" => format!("\n{text}\n"),
        "sh" => format!("\n# {text}\n"),
        _ => format!("\n// {text}\n"),
    };
    append(root, rel, &line);
}

/// The line that tells `problem` in the text `rel`.
fn line(rel: &str, reader: &str, problem: &str) -> String {
    // An agent is told by its name.
    let agent = rel.starts_with("integrations/claude-code/agents/");
    let place = if agent {
        rel.trim_end_matches(".md")
    } else {
        rel
    };
    format!("FAIL  {place}{reader} :: {problem}")
}

#[test]
fn a_checkout_renamed_everywhere_passes_and_one_place_left_behind_in_each_text_is_named() {
    let root = switched();
    let p = root.path();
    let r = check(run, p, &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
    let mut want = PLACES.map(|(rel, reader, left)| {
        let text = fs::read_to_string(p.join(rel)).unwrap();
        let renamed = left.replace("craft:", "craft-review:");
        if text.contains(&renamed) {
            put(p, rel, &text.replacen(&renamed, left, 1));
        } else {
            plant(p, rel, left);
        }
        line(
            rel,
            reader,
            &format!(
                "{left} is written under the plugin's old name — this checkout ships `craft-review`"
            ),
        )
    });
    want.sort_unstable();
    assert_eq!(problems(p), want);
}

#[test]
fn while_the_manifest_says_craft_a_renamed_or_a_dangling_name_in_each_text_is_refused() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let mut want = Vec::new();
    for (rel, reader, _) in PLACES {
        // A log line's prefix, a Rust path and another plugin's name are no references.
        plant(
            p,
            rel,
            "craft: a-message, craft::a_path, my-craft:not-ours; craft-review:review, craft:no-such",
        );
        want.push(line(rel, reader, &format!("craft-review:review is written under a plugin this checkout does not ship — {MANIFEST} names `craft`")));
        want.push(line(rel, reader, "dangling craft:no-such"));
    }
    want.sort_unstable();
    assert_eq!(problems(p), want);
}

#[test]
fn a_name_in_an_engine_s_message_text_is_refused_once() {
    let root = copy_of(&SHIPPED);
    let engine = "integrations/claude-code/src/audit.js";
    append(
        root.path(),
        engine,
        "\nlog(`Run:\\ncraft:no-such-line, or \\`craft:no-such-span\\``)\n",
    );
    assert_eq!(
        problems(root.path()),
        [
            line(engine, "", "dangling craft:no-such-line"),
            line(engine, "", "dangling craft:no-such-span"),
        ]
    );
}

#[test]
fn an_exception_holds_in_its_own_file_alone_and_is_refused_once_gone() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let mut want = Vec::new();
    for (i, e) in EXCEPTIONS.iter().enumerate() {
        let text = fs::read_to_string(p.join(e.file)).unwrap();
        put(p, e.file, &text.replace(e.name, "craft"));
        want.push(line(
            e.file,
            "",
            &format!(
                "no longer holds `{}`, an exception ({}) — drop it from cli/xtask/src/skills/exceptions.rs",
                e.name, e.reason
            ),
        ));
        // Told once however many strings hold it, and test code is not read.
        let other = format!("cli/bin/craft/src/planted_{i}.rs");
        put(
            p,
            &other,
            &format!(
                "const A: [&str; 2] = [\"{0}\", \"the {0}\"];\n#[cfg(test)]\nconst B: &str = \"craft:gone\";\n",
                e.name
            ),
        );
        want.push(line(&other, BINARY, &format!("dangling {}", e.name)));
    }
    want.sort_unstable();
    assert_eq!(problems(p), want);
}
