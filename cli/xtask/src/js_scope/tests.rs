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

/// What the hosts declare they load without an import: the OpenCode package's entries, the pi manifest's
/// extensions, and the `integrations/shared/*.mjs` scripts a skill tells the model to run.
fn declared_by_hosts(repo: &Path) -> BTreeSet<String> {
    let mut declared: BTreeSet<String> = crate::materialize::opencode_entries()
        .map(str::to_owned)
        .into();
    let manifest: serde_json::Value =
        serde_json::from_str(&crate::js::read(&repo.join("package.json")).unwrap()).unwrap();
    let pi = manifest["pi"]["extensions"]
        .as_array()
        .expect("package.json has a pi manifest with extensions");
    declared.extend(
        pi.iter()
            .map(|e| e.as_str().unwrap().trim_start_matches("./").to_owned()),
    );
    let listed = crate::js_boundary::tracked(repo).unwrap();
    let skills: Vec<String> = listed
        .split_terminator('\0')
        .filter(|f| f.starts_with("skills/") && f.ends_with(".md"))
        .map(str::to_owned)
        .collect();
    declared.extend(crate::materialize::scripts_named(repo, &skills).unwrap());
    declared
}

/// A root no host loads any more would keep its closure green: the roots beside the engines are exactly what the
/// hosts declare and the one list the Knip and dependency-cruiser configs share.
#[test]
fn the_host_roots_are_what_the_hosts_declare_and_the_configs_list() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roots: BTreeSet<String> = super::policy::host_roots().collect();
    assert_eq!(roots, declared_by_hosts(&repo), "policy roots vs the hosts");
    assert_eq!(
        roots,
        shipped_node_entries(&repo),
        "policy roots vs SHIPPED_NODE_ENTRIES"
    );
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
