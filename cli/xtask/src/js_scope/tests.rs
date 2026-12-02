use std::collections::BTreeSet;
use std::path::Path;

use crate::cli::{FAILED, PASSED};
use crate::scratch::{Ran, commit_all, dir, git, put, run};

/// A checkout holding every root and exception the policy names, each empty, committed.
fn checkout() -> tempfile::TempDir {
    let repo = dir();
    for f in super::policy::roots().chain(super::policy::exceptions()) {
        put(repo.path(), &f, "");
    }
    commit_all(repo.path());
    repo
}

fn check(root: &Path) -> Ran {
    run(super::run, root, &[])
}

fn unreached(file: &str) -> String {
    format!(
        "check-js-scope: {file} is reached from no host entry and is no listed exception: import it from the module that needs it, delete it if nothing does, or list it with its reason in cli/xtask/src/js_scope/policy.rs"
    )
}

#[test]
fn a_checkout_of_the_policys_own_files_passes() {
    let repo = checkout();
    let ran = check(repo.path());
    assert_eq!(ran.code, PASSED, "{}", ran.err);
    assert_eq!(
        ran.out,
        "check-js-scope: every tracked JS/TS module under integrations/ is reached from a host entry or a listed exception\n"
    );
}

#[test]
fn an_orphan_is_named_and_not_saved_by_a_test_a_comment_a_type_or_an_exception_importing_it() {
    let repo = checkout();
    let root = repo.path();
    put(
        root,
        "integrations/pi/pi-extension.mjs",
        "export * from './middle.mjs' // import('./orphan.mjs')\n/** @type {import('./typed.mjs').T} */\nlet t\n",
    );
    put(
        root,
        "integrations/pi/middle.mjs",
        "await import('../shared/leaf.mjs')\n",
    );
    put(
        root,
        "integrations/shared/leaf.mjs",
        "import '../pi/middle.mjs'\n",
    );
    let orphan = "integrations/pi/orphan.mjs";
    put(root, orphan, "export const unused = 1\n");
    put(root, "integrations/pi/typed.mjs", "export const T = 1\n");
    put(
        root,
        "integrations/shared/fixtures/semgrep/child-process-cjs.js",
        "require('../../../pi/orphan.mjs')\n",
    );
    put(
        root,
        "integrations/shared/engine-harness.mjs",
        "import '../pi/orphan.mjs'\n",
    );
    put(
        root,
        "integrations/pi/unit.test.mjs",
        "import './orphan.mjs'\n",
    );
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, FAILED);
    assert_eq!(
        ran.err,
        format!(
            "{}\n{}\n",
            unreached(orphan),
            unreached("integrations/pi/typed.mjs")
        )
    );
    git(root, &["rm", "-q", orphan, "integrations/pi/typed.mjs"]);
    let ran = check(root);
    assert_eq!(ran.code, PASSED, "{}", ran.err);
}

/// Only an exact file is excepted: a sibling in a built-engine, fixture or config directory, a test outside the
/// Vitest paths or an engine source no root names is still a module to reach. A declaration file holds no code.
#[test]
fn an_exception_is_a_file_not_its_directory() {
    let repo = checkout();
    let root = repo.path();
    let extras = [
        "integrations/claude-code/src/extra.js",
        "integrations/claude-code/workflows/extra.js",
        "integrations/made-up/extra.test.mjs",
        "integrations/shared/config/extra.mjs",
        "integrations/shared/extra.tsx",
        "integrations/shared/fixtures/semgrep/extra.js",
    ];
    for f in extras {
        put(root, f, "");
    }
    put(
        root,
        "integrations/shared/extra.d.ts",
        "export type T = 1\n",
    );
    put(root, "integrations/shared/extra.test.mjs", "");
    put(root, "outside/extra.mjs", "");
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, FAILED);
    let expected: String = extras
        .iter()
        .map(|f| format!("{}\n", unreached(f)))
        .collect();
    assert_eq!(ran.err, expected);
}

#[test]
fn a_policy_entry_git_does_not_track_turns_the_check_red() {
    let repo = checkout();
    let root = repo.path();
    for gone in [
        "integrations/shared/run-tsc.mjs",
        "integrations/pi/pi-extension.mjs",
        "integrations/shared/config/knip.config.js",
    ] {
        git(root, &["rm", "-q", "--cached", gone]);
        let ran = check(root);
        assert_eq!(ran.code, FAILED, "{gone}");
        assert_eq!(
            ran.err,
            format!(
                "check-js-scope: the policy names {gone}, which git does not track; drop it from cli/xtask/src/js_scope/policy.rs\n"
            )
        );
        git(root, &["add", gone]);
    }
}

#[test]
fn a_host_module_may_not_load_an_exception_a_test_or_what_is_not_there() {
    let repo = checkout();
    let root = repo.path();
    let entry = "integrations/shared/craft-bin.mjs";
    put(root, entry, "");
    put(root, "skills/s/SKILL.md", &tells(entry));
    put(root, "integrations/shared/yes.test.mjs", "");
    put(root, "outside.cjs", "");
    commit_all(root);
    for (spec, why) in [
        (
            "./fixtures/semgrep/child-process.mjs",
            "no host module may load",
        ),
        ("./yes.test.mjs", "no host module may load"),
        ("./check-dup.mjs", "no host module may load"),
        ("./run-tsc.mjs", "no host module may load"),
        (
            "../claude-code/workflows/review.js",
            "no host module may load",
        ),
        ("../../outside.cjs", "no host module may load"),
        ("./missing.mjs", "which is not in the checkout"),
        ("../../../climbs.mjs", "which resolves outside the checkout"),
    ] {
        put(root, entry, &format!("import '{spec}'\n"));
        let ran = check(root);
        assert_eq!(ran.code, FAILED, "{spec}");
        assert!(
            ran.err
                .starts_with(&format!("check-js-scope: {entry} imports ")),
            "{spec}: {}",
            ran.err
        );
        assert!(ran.err.contains(why), "{spec}: {}", ran.err);
        assert_eq!(ran.err.lines().count(), 1, "{spec}: {}", ran.err);
    }
    // An untracked file is not in the checkout either, even with the file on disk.
    put(root, "integrations/shared/untracked.mjs", "");
    put(root, entry, "import './untracked.mjs'\n");
    let ran = check(root);
    assert_eq!(
        ran.err,
        format!("check-js-scope: {entry} imports ./untracked.mjs, which is not in the checkout\n")
    );
}

/// A module the scan cannot read could load anything: it is refused, never passed over.
#[test]
fn a_reached_module_with_an_unreadable_import_is_refused() {
    let repo = checkout();
    let root = repo.path();
    let entry = "integrations/opencode/plugin/tui/tui.mjs";
    for (text, said) in [
        (
            "await import(name)\n",
            "import(name) names no module the scan can read",
        ),
        (
            "require(`./${name}.cjs`)\n",
            "require(`./${name}.cjs`) names no module the scan can read",
        ),
        ("import x from './a\\x2emjs'\n", "is written with an escape"),
        ("let a: number = 1\n", "its syntax tree has an error"),
    ] {
        put(root, entry, text);
        let ran = check(root);
        assert_eq!(ran.code, FAILED, "{text}");
        assert!(
            ran.err.starts_with(&format!("check-js-scope: {entry}: ")),
            "{text}: {}",
            ran.err
        );
        assert!(ran.err.contains(said), "{text}: {}", ran.err);
    }
    // A module no entry reaches is not read: an exception may import what it likes.
    put(root, entry, "");
    put(
        root,
        "integrations/shared/run-tsc.mjs",
        "await import(name)\n",
    );
    assert_eq!(check(root).code, PASSED);
}

/// The OpenCode package walks the same imports: a template import, an import-equals and a `require()` load their
/// modules, a type an `as` names loads nothing.
#[test]
fn what_loads_reaches_as_the_package_reads_it() {
    let repo = checkout();
    let root = repo.path();
    put(
        root,
        "integrations/opencode/plugin/index.ts",
        "const tpl = await import(`./tpl.ts`)\nimport eq = require('./eq.cjs')\nconst req = require('./req.cjs')\nconst v = tpl as import('./typed.ts').T\n",
    );
    for f in ["tpl.ts", "eq.cjs", "req.cjs", "typed.ts"] {
        put(root, &format!("integrations/opencode/plugin/{f}"), "");
    }
    commit_all(root);
    let ran = check(root);
    assert_eq!(ran.code, FAILED);
    assert_eq!(
        ran.err,
        format!("{}\n", unreached("integrations/opencode/plugin/typed.ts"))
    );
}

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

fn tells(script: &str) -> String {
    format!("run `node {script}` when there is no sh\n")
}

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
        "check-js-scope: {md} tells a host to run {script}, which is no direct integrations/shared/*.mjs script: a host may be told to run only such a script, the only kind the OpenCode package carries\n"
    )
}

/// A script a host's Markdown names outside `integrations/shared/<name>.mjs` is neither rooted nor carried by the
/// OpenCode package, so it is refused, tracked or not, a tool or a root alike; a name of a file that is no script
/// is prose, not an instruction to run it.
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
        ] {
            put(root, md, &tells(script));
            commit_all(root);
            let ran = check(root);
            assert_eq!(ran.code, FAILED, "{md} {script}");
            assert_eq!(ran.err, off_shape(md, script), "{md} {script}");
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

#[test]
fn every_engine_root_and_its_built_engine_are_named() {
    let roots: Vec<String> = super::policy::roots().collect();
    let exceptions: Vec<String> = super::policy::exceptions().collect();
    for e in ["audit", "review", "rust-audit", "triage-findings"] {
        assert!(
            roots.contains(&format!("integrations/claude-code/src/{e}.js")),
            "{e}"
        );
        assert!(
            exceptions.contains(&format!("integrations/claude-code/workflows/{e}.js")),
            "{e}"
        );
    }
    for wrapper in crate::wrappers::WRAPPERS {
        assert!(exceptions.iter().any(|x| x == wrapper.0), "{}", wrapper.0);
    }
}

/// The repository's `integrations/shared/shipped-entries.mjs` list, read from its literal.
fn shipped_node_entries(repo: &Path) -> BTreeSet<String> {
    let text = crate::js::read(&repo.join("integrations/shared/shipped-entries.mjs")).unwrap();
    let (_, list) = text
        .split_once("export const SHIPPED_NODE_ENTRIES = [")
        .expect("shipped-entries.mjs exports SHIPPED_NODE_ENTRIES as an array literal");
    let (list, _) = list.split_once(']').expect("the array literal closes");
    list.split('\'')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The root package.json's `pi` manifest's list under `key`, each path without its leading `./`.
fn pi_manifest(repo: &Path, key: &str) -> BTreeSet<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&crate::js::read(&repo.join("package.json")).unwrap()).unwrap();
    manifest["pi"][key]
        .as_array()
        .unwrap_or_else(|| panic!("package.json has a pi manifest with {key}"))
        .iter()
        .map(|e| e.as_str().unwrap().trim_start_matches("./").to_owned())
        .collect()
}

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A root no host loads any more would keep its closure green: the roots no Markdown names are exactly what the
/// hosts declare (the OpenCode package's entries and the pi manifest's extensions), its skills are where the policy
/// reads pi's Markdown, and with the scripts the hosts' Markdown names they are the one list the Knip and
/// dependency-cruiser configs share.
#[test]
fn the_host_roots_are_what_the_hosts_declare_and_the_configs_list() {
    let repo = repo();
    let roots: BTreeSet<String> = super::policy::host_roots().collect();
    let mut declared: BTreeSet<String> = crate::materialize::opencode_entries()
        .map(str::to_owned)
        .into();
    declared.extend(pi_manifest(&repo, "extensions"));
    assert_eq!(roots, declared, "policy roots vs the hosts");
    assert_eq!(
        pi_manifest(&repo, "skills"),
        BTreeSet::from([super::policy::PI_SKILLS.to_owned()]),
        "the policy's pi skills vs the pi manifest"
    );
    let listed = crate::js_boundary::tracked(&repo).unwrap();
    let named = super::markdown::named_by_markdown(&repo, listed.split_terminator('\0')).unwrap();
    let mut all = roots;
    all.extend(named.into_iter().map(|(_, script)| script));
    assert_eq!(
        all,
        shipped_node_entries(&repo),
        "policy roots and the Markdown's scripts vs SHIPPED_NODE_ENTRIES"
    );
}

/// The gate reads at least every Markdown file the OpenCode package carries: a tree the package starts reading
/// whole is one the gate roots its walk in.
#[test]
fn the_markdown_the_opencode_package_carries_is_markdown_the_gate_reads() {
    let files = crate::materialize::opencode_package_files(&repo()).unwrap();
    let md: Vec<&String> = files.iter().filter(|f| f.ends_with(".md")).collect();
    assert!(md.iter().any(|f| f.starts_with("skills/")), "{md:?}");
    for f in md {
        assert!(crate::materialize::host_markdown(f), "{f}");
    }
    for f in ["skills/a/x.json", "content/x.mdx", "skills.md"] {
        assert!(!crate::materialize::host_markdown(f), "{f}");
    }
}

#[test]
fn a_test_is_one_the_vitest_paths_collect() {
    for f in [
        "integrations/shared/a.test.mjs",
        "integrations/opencode/plugin/a.test.mjs",
        "integrations/pi/a.test.mjs",
    ] {
        assert!(super::policy::test(f), "{f}");
        assert!(super::policy::exempt(f), "{f}");
    }
    for f in [
        "integrations/not-shared/a.test.mjs",
        "integrations/pi/a.test.js",
        "integrations/pi/node_modules/a.test.mjs",
        "integrations/sharedness/a.test.mjs",
        "integrations/shared/a.mjs",
    ] {
        assert!(!super::policy::test(f), "{f}");
        assert!(!super::policy::exempt(f), "{f}");
    }
    assert!(super::policy::exempt("integrations/shared/a.d.ts"));
    assert!(!super::policy::test("integrations/shared/a.d.ts"));
}
