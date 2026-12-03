use std::path::Path;

use super::{SKIPPED_SKILLS, module_closure, npm_imports_of, package_files};
use crate::scratch::{dir, put};

fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn an_npm_package_loaded_at_run_time_is_read_a_type_only_one_node_and_the_hosts_are_not() {
    let text = [
        "import type { P } from '@opencode-ai/plugin'",
        "import { tool } from '@opencode-ai/plugin'",
        "import fs from 'node:fs'",
        "import { x } from './x.ts'",
        "const z = await import('zod')",
        "import { createSignal } from 'solid-js'",
    ]
    .join("\n");
    let tui = "integrations/opencode/plugin/tui/tui.mjs";
    assert_eq!(
        npm_imports_of("p/index.ts", &text).unwrap(),
        ["@opencode-ai/plugin", "solid-js", "zod"]
    );
    assert_eq!(
        npm_imports_of("p/tui/tui.ts", &text).unwrap(),
        ["@opencode-ai/plugin", "solid-js", "zod"]
    );
    // The TUI entry is JavaScript: its sample without the TypeScript-only line.
    let js = text.lines().skip(1).collect::<Vec<_>>().join("\n");
    assert_eq!(
        npm_imports_of(tui, &js).unwrap(),
        ["@opencode-ai/plugin", "zod"]
    );
    let v1 = "integrations/opencode/plugin/host-v1.ts";
    assert_eq!(npm_imports_of(v1, &text).unwrap(), ["solid-js", "zod"]);
}

#[test]
fn no_shipped_module_imports_an_npm_package_and_the_closure_refuses_one_that_does() {
    for f in package_files(repo()).unwrap() {
        let code = [".ts", ".mts", ".mjs", ".js"]
            .iter()
            .any(|e| f.ends_with(e));
        if code {
            let text = std::fs::read_to_string(repo().join(&f)).unwrap();
            assert_eq!(
                npm_imports_of(&f, &text).unwrap(),
                Vec::<String>::new(),
                "{f}"
            );
        }
    }
    let root = dir();
    put(root.path(), "p/i.ts", "import { x } from './x.ts'\n");
    put(
        root.path(),
        "p/x.ts",
        "import { tool } from '@opencode-ai/plugin'\nimport z from 'zod'\n",
    );
    let err = module_closure(root.path(), &strings(&["p/i.ts"])).unwrap_err();
    assert_eq!(
        err,
        "p/x.ts imports @opencode-ai/plugin, zod at run time; the package installs no dependencies"
    );
}

#[test]
fn the_closure_follows_imports_across_directories_and_refuses_one_that_is_not_there() {
    let root = dir();
    put(
        root.path(),
        "p/i.ts",
        "import { x } from './x.ts'\nimport type { T } from './t.js'\n",
    );
    put(
        root.path(),
        "p/x.ts",
        "await import('../integrations/shared/y.mjs')\n/** @type {import('./d.js').D} */\nlet d\n",
    );
    put(root.path(), "p/d.d.ts", "export type D = number\n");
    put(
        root.path(),
        "integrations/shared/y.mjs",
        "import './y.mjs'\n",
    );
    put(root.path(), "integrations/shared/unused.mjs", "");
    let got = module_closure(root.path(), &strings(&["p/i.ts"])).unwrap();
    assert_eq!(
        got,
        ["integrations/shared/y.mjs", "p/d.d.ts", "p/i.ts", "p/x.ts"]
    );
    put(root.path(), "p/x.ts", "import { z } from './gone.ts'\n");
    let err = module_closure(root.path(), &strings(&["p/i.ts"])).unwrap_err();
    assert_eq!(
        err,
        "p/x.ts imports ./gone.ts, which is not in the checkout"
    );
}

#[test]
fn skill_discovery_reports_a_file_type_error() {
    let root = dir();
    put(root.path(), "skills/sample/SKILL.md", "# Sample");
    let skill = root.path().join("skills/sample");
    // DirEntry may cache the type; removing the entry would not reliably fail file_type().
    let absent = skill.join("absent");
    let cause = std::fs::metadata(&absent).unwrap_err();
    let err = super::skill_files(root.path(), &mut Vec::new(), |_| {
        std::fs::metadata(&absent).map(|m| m.file_type())
    })
    .unwrap_err();
    assert_eq!(err, format!("{}: {cause}", skill.display()));
}

#[cfg(unix)]
#[test]
fn the_closure_reports_metadata_errors_on_either_import_candidate() {
    let root = dir();
    // A type-only import, the one a declaration file may satisfy.
    put(
        root.path(),
        "entry.ts",
        "/** @type {import('./mod.js').T} */\nlet t\n",
    );
    let entries = strings(&["entry.ts"]);
    let check_loop = |name: &str| {
        let candidate = root.path().join(name);
        std::os::unix::fs::symlink(name, &candidate).unwrap();
        let cause = std::fs::metadata(&candidate).unwrap_err();
        let err = module_closure(root.path(), &entries).unwrap_err();
        assert_eq!(err, format!("{}: {cause}", candidate.display()));
        std::fs::remove_file(&candidate).unwrap();
    };
    put(root.path(), "mod.d.ts", "export {};\n");
    check_loop("mod.js");
    assert_eq!(
        module_closure(root.path(), &entries).unwrap(),
        ["entry.ts", "mod.d.ts"]
    );
    std::fs::remove_file(root.path().join("mod.d.ts")).unwrap();
    check_loop("mod.d.ts");
}

#[test]
fn an_import_candidate_that_is_a_directory_is_not_a_file() {
    let root = dir();
    put(root.path(), "entry.ts", "type T = import('./mod.js').T\n");
    std::fs::create_dir(root.path().join("mod.js")).unwrap();
    put(root.path(), "mod.d.ts", "export {};\n");
    assert_eq!(
        module_closure(root.path(), &strings(&["entry.ts"])).unwrap(),
        ["entry.ts", "mod.d.ts"]
    );
}

#[test]
fn a_declaration_file_satisfies_only_a_type_only_import() {
    let root = dir();
    put(root.path(), "mod.d.ts", "export type T = number\n");
    put(root.path(), "other.d.ts", "export type O = number\n");
    put(root.path(), "decl.d.ts", "export * from './other.js'\n");
    for (text, more) in [
        ("/** @type {import('./mod.js').T} */\nlet t\n", "mod.d.ts"),
        ("type T = import('./mod.js').T\n", "mod.d.ts"),
        ("let q: typeof import('./mod.js')\n", "mod.d.ts"),
        ("export * from './decl.js'\n", ""),
    ] {
        put(root.path(), "entry.ts", text);
        let got = module_closure(root.path(), &strings(&["entry.ts"]));
        if more.is_empty() {
            // A value import of a module that is only declared stays refused even when its declarations re-export.
            assert_eq!(
                got.unwrap_err(),
                "entry.ts imports ./decl.js, which is not in the checkout",
                "{text}"
            );
        } else {
            assert_eq!(got.unwrap(), ["entry.ts", more], "{text}");
        }
    }
    put(
        root.path(),
        "entry.ts",
        "/** @type {import('./decl.js').D} */\nlet d\n",
    );
    assert_eq!(
        module_closure(root.path(), &strings(&["entry.ts"])).unwrap(),
        ["decl.d.ts", "entry.ts", "other.d.ts"]
    );
    for text in [
        "import './mod.js'\n",
        "export { T } from './mod.js'\n",
        "await import('./mod.js')\n",
    ] {
        put(root.path(), "entry.ts", text);
        assert_eq!(
            module_closure(root.path(), &strings(&["entry.ts"])).unwrap_err(),
            "entry.ts imports ./mod.js, which is not in the checkout",
            "{text}"
        );
    }
}

#[test]
fn an_import_that_climbs_out_of_the_checkout_is_refused() {
    let scratch = dir();
    let root = scratch.path().join("checkout");
    put(scratch.path(), "outside.mjs", "");
    put(&root, "p/i.mjs", "import '../../outside.mjs'\n");
    assert_eq!(
        module_closure(&root, &strings(&["p/i.mjs"])).unwrap_err(),
        "p/i.mjs imports ../../outside.mjs, which resolves outside the checkout"
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_skill_marker_is_reported_not_skipped() {
    let root = dir();
    put(root.path(), "skills/sample/notes.md", "notes");
    let marker = root.path().join("skills/sample/SKILL.md");
    std::os::unix::fs::symlink("SKILL.md", &marker).unwrap();
    let cause = std::fs::metadata(&marker).unwrap_err();
    let err =
        super::skill_files(root.path(), &mut Vec::new(), std::fs::DirEntry::file_type).unwrap_err();
    assert_eq!(err, format!("{}: {cause}", marker.display()));
    // A skill directory with no marker at all is still passed over.
    std::fs::remove_file(&marker).unwrap();
    let mut out = Vec::new();
    super::skill_files(root.path(), &mut out, std::fs::DirEntry::file_type).unwrap();
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn the_checkouts_package_carries_the_entries_what_they_reach_and_the_opencode_content() {
    let files = package_files(repo()).unwrap();
    for f in [
        "integrations/opencode/plugin/index.ts",
        "integrations/opencode/plugin/tui/tui.mjs",
        "integrations/opencode/plugin/plugin-content.ts",
        "integrations/shared/craft-run.mjs",
        "integrations/shared/craft-bin.mjs",
        "integrations/shared/craft-fetch.sh",
        "integrations/shared/craft-fetch-http.sh",
        "integrations/shared/craft-hook-repo.sh",
        "integrations/opencode/agents/review-task.md",
        "integrations/opencode/commands/craft-review.md",
        "integrations/claude-code/agents/rust-reviewer.md",
        "skills/rust-review/SKILL.md",
        "skills/review-rules/SKILL.md",
        "skills/audit/SKILL.md",
        "integrations/opencode/commands/audit.md",
        "content/profiles/rust.json",
        "bin/craft",
        "integrations/claude-code/.claude-plugin/plugin.json",
    ] {
        assert!(files.iter().any(|x| x == f), "{f}");
    }
    for f in &files {
        assert!(
            !f.ends_with(".test.mjs") && !f.contains("node_modules") && !f.contains("package-lock"),
            "{f}"
        );
    }
    // Named here, not read from SKIPPED_SKILLS, so dropping one from the list reddens this: each drives craft's
    // runs through a tool OpenCode lacks (`codex exec`).
    let codex_only = ["codex-review", "codex-triage", "codex-audit"];
    assert_eq!(SKIPPED_SKILLS, codex_only);
    for skill in codex_only {
        assert!(
            !files
                .iter()
                .any(|f| f.starts_with(&format!("skills/{skill}/"))),
            "{skill}"
        );
    }
    // The entry skill: OpenCode's own body alone, not the checkout's switch or another host's file beside it.
    let entry: Vec<&String> = files
        .iter()
        .filter(|f| f.starts_with("skills/craft/"))
        .collect();
    assert_eq!(entry, ["skills/craft/SKILL.md"]);
}

#[test]
fn an_own_skill_stands_in_for_the_checkouts_skill_of_its_name() {
    let root = dir();
    put(root.path(), "skills/craft/SKILL.md", "switch");
    put(root.path(), "skills/craft/codex.md", "codex");
    put(root.path(), "skills/other/SKILL.md", "other");
    put(
        root.path(),
        "integrations/opencode/skills/craft/SKILL.md",
        "own",
    );
    put(
        root.path(),
        "integrations/opencode/skills/craft/more.md",
        "more",
    );
    put(
        root.path(),
        "integrations/opencode/skills/empty/notes.md",
        "no marker",
    );
    let mut out = Vec::new();
    super::skill_files(root.path(), &mut out, std::fs::DirEntry::file_type).unwrap();
    out.sort();
    assert_eq!(
        out,
        [
            "skills/craft/SKILL.md",
            "skills/craft/more.md",
            "skills/other/SKILL.md"
        ]
    );
    let own = super::own_skills(root.path()).unwrap();
    assert_eq!(own.iter().collect::<Vec<_>>(), ["craft"]);
    assert_eq!(
        super::source_of(&own, "skills/craft/SKILL.md"),
        "integrations/opencode/skills/craft/SKILL.md"
    );
    assert_eq!(
        super::source_of(&own, "skills/other/SKILL.md"),
        "skills/other/SKILL.md"
    );
    assert_eq!(super::source_of(&own, "skills/craft"), "skills/craft");
}

#[test]
fn the_scripts_a_package_carries_are_those_its_own_skill_bodies_name_not_the_switch() {
    let root = dir();
    put(
        root.path(),
        "skills/craft/SKILL.md",
        "switch: integrations/shared/switch.mjs",
    );
    put(
        root.path(),
        "skills/other/SKILL.md",
        "run integrations/shared/other.mjs",
    );
    put(
        root.path(),
        "integrations/opencode/skills/craft/SKILL.md",
        "own: integrations/shared/own.mjs",
    );
    let content = strings(&["skills/craft/SKILL.md", "skills/other/SKILL.md"]);
    assert_eq!(
        super::scripts_of(root.path(), &content).unwrap(),
        [
            "integrations/shared/other.mjs",
            "integrations/shared/own.mjs"
        ]
    );
}

#[test]
fn own_skills_that_cannot_be_listed_are_refused_and_none_at_all_are_none() {
    let root = dir();
    assert!(super::own_skills(root.path()).unwrap().is_empty());
    put(
        root.path(),
        "integrations/opencode/skills",
        "a file, not a directory",
    );
    let err = super::own_skills(root.path()).unwrap_err();
    assert!(err.contains("integrations/opencode/skills"), "{err}");
}

#[test]
fn only_the_server_entry_reaches_the_1x_module_and_only_through_a_dynamic_import() {
    let entry = "integrations/opencode/plugin/index.ts";
    let code = |f: &str| [".ts", ".mjs", ".js"].iter().any(|e| f.ends_with(e));
    for f in package_files(repo())
        .unwrap()
        .iter()
        .filter(|f| code(f) && *f != entry)
    {
        let text = std::fs::read_to_string(repo().join(f)).unwrap();
        let read = super::imports::specs_of(f, &text).unwrap();
        assert!(!read.iter().any(|s| s == "./host-v1.ts"), "{f}");
    }
    let text = std::fs::read_to_string(repo().join(entry)).unwrap();
    assert!(
        text.contains("await import('./host-v1.ts')"),
        "the server entry loads it lazily"
    );
}

#[test]
fn install_sh_leaves_out_the_same_skills() {
    let install = std::fs::read_to_string(repo().join("integrations/opencode/install.sh")).unwrap();
    let case = format!(
        "case \"$(basename \"$d\")\" in {}) continue",
        SKIPPED_SKILLS.join("|")
    );
    assert!(install.contains(&case), "{case}");
}
