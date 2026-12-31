//! A rename of the plugin done half way (realm @nick/craft, #1097), told over a copy of this checkout: with everything
//! else renamed, a name or a prefix with no literal name after it left behind in any class of shipped text is refused;
//! while the manifest says `craft`, one already renamed is.
#![cfg(unix)]

use std::fs;
use std::path::Path;

use super::super::super::exceptions::EXCEPTIONS;
use super::super::super::run;
use super::prefixes::{ENGINES, MANIFEST, problems, switched};
use super::{SHIPPED, append, copy_of};
use crate::cli::PASSED;
use crate::scratch::{put, run as check};

const BINARY: &str = " (the binary's non-test code)";
const HOST: &str = " (shipped host code)";

/// One text of each class a name is read from: its file, what its line in the report adds to that, and a name of the
/// old prefix, the file's own where it holds one.
const PLACES: [(&str, &str, &str); 36] = [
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
    // The help text of a command and of an argument.
    ("cli/bin/craft/src/main.rs", BINARY, "craft:review"),
    ("cli/bin/craft/src/runs.rs", BINARY, "craft:retro"),
    ("cli/bin/craft/src/engine_map.rs", BINARY, "craft:review"),
    (
        "integrations/shared/service-agent.mjs",
        HOST,
        "craft:engine-service",
    ),
    ("integrations/opencode/plugin/tools.ts", HOST, "craft:audit"),
    ("integrations/pi/run-tool.mjs", HOST, "craft:review"),
    ("integrations/shared/pr-reply-hook.sh", HOST, "craft:review"),
    ("README.md", "", "craft:audit"),
    ("docs/LESSONS.md", "", "craft:review"),
    ("docs/cli.md", "", "craft:review-init"),
    ("docs/observability.md", "", "craft:retro"),
    ("integrations/codex/README.md", "", "craft:craft"),
    ("integrations/developer/README.md", "", "craft:review"),
    ("integrations/opencode/README.md", "", "craft:review"),
    ("evals/evals.json", "", "craft:audit"),
    ("evals/README.md", "", "craft:review"),
    ("content/profiles/rust.json", "", "craft:review"),
    ("content/schemas/findings.schema.json", "", "craft:review"),
    (
        "cli/crates/craft-store/src/store-readme.md",
        "",
        "craft:review",
    ),
];

/// The places that say the plugin with no literal name after it, as each writes it: an open prefix, an install command.
const OPEN: [(&str, &str, &str); 5] = [
    (
        "integrations/claude-code/agents/rust-reviewer.md",
        "",
        "craft:<name>",
    ),
    (
        "cli/crates/craft-triage/src/step/answer.rs",
        BINARY,
        "craft:{ENGINE}",
    ),
    (
        "integrations/shared/cli-step-answer.mjs",
        HOST,
        "craft:${engine}",
    ),
    (
        "integrations/shared/cli-step-rounds.mjs",
        HOST,
        "craft:${k.engine}",
    ),
    ("README.md", "", "craft@craft"),
];

/// A log line's prefix, a Rust path, another plugin's name, a release, an address and another marketplace: no
/// references, and no name of craft's plugins left open.
const PASSED_OVER: &str = "craft: a-message, craft-review: {x}, craft::a_path, my-craft:not-ours, my-craft:{x}, \
     my-craft@craft, gurinderu/craft@v0.72.0, craft@localhost, @nick/craft, craft@craft-foo";

/// What is said of `name` once the manifest names `craft-review`.
fn left_behind(name: &str) -> String {
    format!("{name} is written under the plugin's old name — this checkout ships `craft-review`")
}

/// What is said of `name` while the manifest names `craft`.
fn too_early(name: &str) -> String {
    format!(
        "{name} is written under a plugin this checkout does not ship — {MANIFEST} names `craft`"
    )
}

/// Appends `text` to `rel` where that file's reader takes it: a string of a Rust file, a JSON
/// string that quotes it with a line break for each space, else a comment or prose.
fn plant(root: &Path, rel: &str, text: &str) {
    let line = match rel.rsplit_once('.').map_or("", |(_, ext)| ext) {
        "rs" => format!("\npub const PLANTED: &str = \"{text}\";\n"),
        "json" => format!(
            "\n{}\n",
            serde_json::json!(format!("\"{}\"", text.replace(' ', "\n")))
        ),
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
    let mut want = Vec::new();
    for (rel, reader, left) in PLACES.into_iter().chain(OPEN) {
        let text = fs::read_to_string(p.join(rel)).unwrap();
        let renamed = left.replacen("craft", "craft-review", 1);
        if text.contains(&renamed) {
            put(p, rel, &text.replacen(&renamed, left, 1));
        } else {
            plant(p, rel, left);
        }
        want.push(line(rel, reader, &left_behind(left)));
    }
    for (rel, reader, _) in PLACES {
        plant(p, rel, &format!("{PASSED_OVER} craft:{{planted}}"));
        want.push(line(rel, reader, &left_behind("craft:{planted}")));
    }
    want.sort_unstable();
    assert_eq!(problems(p), want);
}

#[test]
fn while_the_manifest_says_craft_a_renamed_or_a_dangling_name_in_each_text_is_refused() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let mut want = Vec::new();
    let early = [
        "craft-review:review",
        "craft-review:{x}",
        "craft-developer:<x>",
        "craft-review@craft",
        "craft-developer@craft",
    ];
    for (rel, reader, _) in PLACES {
        plant(
            p,
            rel,
            &format!(
                "{PASSED_OVER} craft:{{x}} craft@craft {} craft:no-such",
                early.join(" ")
            ),
        );
        want.extend(early.map(|name| line(rel, reader, &too_early(name))));
        want.push(line(rel, reader, "dangling craft:no-such"));
    }
    let nested = "docs/nested/deep.md";
    put(p, nested, "craft:no-such\n");
    want.push(line(nested, "", "dangling craft:no-such"));
    // A doc may name a developer skill, and a rubric file that is not there: its prefixes alone are judged.
    plant(
        p,
        "README.md",
        "The craft:nixos skill, `rust-web` and `rust-review/gone.md`.",
    );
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
        "\nlog(`Run:\\ncraft:no-such-line, or \\`craft:no-such-span\\``)\n\
         log(`craft-review:\\ncraft-review:<line>\\nor \\`craft-review:${span}\\``)\n",
    );
    assert_eq!(
        problems(root.path()),
        [
            line(engine, "", &too_early("craft-review:${span}")),
            line(engine, "", &too_early("craft-review:<line>")),
            line(engine, "", "dangling craft:no-such-line"),
            line(engine, "", "dangling craft:no-such-span"),
        ]
    );
}

#[test]
fn a_name_beside_the_engines_and_an_install_command_alone_in_its_text_are_refused_once() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let beside = ["nested/deep.js", "helper.mjs"].map(|f| format!("{ENGINES}/{f}"));
    for file in &beside {
        put(p, file, "// craft:no-such\n");
    }
    let mut want = beside
        .each_ref()
        .map(|file| line(file, HOST, "dangling craft:no-such"))
        .to_vec();
    // Nothing else there makes a reader take the text: no prefix, no backtick, no word "skill".
    for (file, reader, text) in [
        ("integrations/shared/planted.sh", HOST, "# {}\n"),
        ("integrations/shared/planted.mjs", HOST, "// {}\n"),
        (
            "cli/bin/craft/src/planted.rs",
            BINARY,
            "const A: &str = \"{}\";\n",
        ),
    ] {
        put(p, file, &text.replace("{}", "craft-review@craft"));
        want.push(line(file, reader, &too_early("craft-review@craft")));
    }
    want.sort_unstable();
    assert_eq!(problems(p), want);
}

/// Each text of the binary clap prints or an attribute holds, and beside each a comment or test code that is neither.
const HELP: &str = r#"//! craft:module-doc
/// craft:type-help
#[derive(Debug, clap::Args)]
pub struct A {
    /// craft:field-help
    #[arg(long, help = "craft:attribute-help")]
    a: bool,
    /** craft:block-help, and the nixos
     * skill. */
    b: bool,
    #[doc = "craft:doc-attribute-help"]
    c: bool,
    // craft:comment
    //// craft:four-slashes
    /* craft:block-comment */
    d: bool,
    /// craft:test-field
    #[arg(help = "craft:test-attribute")]
    #[cfg(test)]
    #[arg(long)]
    e: bool,
}
#[derive(Subcommand)]
enum B {
    /// craft:variant-help, and the specs
    /// skill, its name and the word on two lines.
    One {
        /// craft:nested-help
        f: bool,
    },
}
#[derive(
    Clone,
    ValueEnum,
)]
enum C {
    /// craft:value-help
    X,
}
#[derive(Parser)]
#[command(about = r"craft:about-help")]
/// craft:parser-help, craft-review:<help>
struct D;
/// craft:rustdoc
#[derive(Debug, thiserror::Error)]
enum E {
    /// craft:variant-rustdoc
    #[error("craft:error-text")]
    X,
}
/// craft:function-rustdoc
#[doc = "craft:doc-attribute"]
fn f() {}
/// craft:test-type
#[derive(Parser)]
#[command(about = "craft:test-about")]
#[cfg(test)]
struct T {
    /// craft:test-type-field
    x: bool,
}
"#;

#[test]
fn a_name_in_the_binary_s_help_or_an_attribute_is_refused_and_in_no_other_comment() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let rel = "cli/bin/craft/src/planted.rs";
    put(p, rel, HELP);
    let mut want: Vec<String> = [
        "type-help",
        "field-help",
        "attribute-help",
        "block-help",
        "doc-attribute-help",
        "variant-help",
        "nested-help",
        "value-help",
        "about-help",
        "parser-help",
        "error-text",
    ]
    .iter()
    .map(|name| line(rel, BINARY, &format!("dangling craft:{name}")))
    .collect();
    want.push(line(rel, BINARY, &too_early("craft-review:<help>")));
    for skill in ["specs", "nixos"] {
        want.push(line(rel, BINARY, &format!("names the skill `{skill}`, which only the developer delivery carries — a skill the review loads by name is marked review or both in skills/deliveries.json")));
    }
    want.sort_unstable();
    assert_eq!(problems(p), want);
}

#[test]
fn an_exception_holds_in_its_own_file_alone_and_is_refused_once_gone() {
    let root = switched();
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
        let (_, after) = e.name.split_once(':').unwrap();
        let literal = after.starts_with(|c: char| c.is_ascii_lowercase());
        let problem = if literal {
            format!("dangling {}", e.name)
        } else {
            left_behind(e.name)
        };
        want.push(line(&other, BINARY, &problem));
    }
    want.sort_unstable();
    assert_eq!(problems(p), want);
}
