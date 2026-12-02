//! The host entries `check-js-scope` walks from, and the modules it excepts (realm @nick/craft, #562). Each exception
//! is an exact file with the reason it is not reached; a sibling does not share it.

use std::path::Path;

/// The Claude Code engines: the Workflow tool loads each `src/<engine>.js` as built into `workflows/<engine>.js`.
const ENGINES: [&str; 4] = ["audit", "review", "rust-audit", "triage-findings"];

/// What a host loads without an import from another module beyond the OpenCode package's entries, which the
/// package's own materializer names, and the scripts a host's Markdown names, with who loads it. A test holds these to
/// the hosts' declarations.
const ROOTS: [(&str, &str); 1] = [(
    "integrations/pi/pi-extension.mjs",
    "the pi extension the root package.json's `pi` manifest loads",
)];

/// The pi package's skills, the root package.json's `pi.skills` (a test holds it there).
pub const PI_SKILLS: &str = "integrations/pi/skills";

/// The roots beside the engines no Markdown names: the OpenCode package's two exports and the stub it keeps, then
/// `ROOTS`.
pub fn host_roots() -> impl Iterator<Item = String> {
    crate::materialize::opencode_entries()
        .into_iter()
        .chain(ROOTS.iter().map(|(f, _)| *f))
        .map(str::to_owned)
}

/// Whether `rel` is Markdown a host hands its model: what the OpenCode package and Claude Code ship, and pi's skills.
fn declares(rel: &str) -> bool {
    crate::materialize::host_markdown(rel)
        || rel
            .strip_prefix(PI_SKILLS)
            .is_some_and(|r| r.starts_with('/'))
}

/// Each `(markdown, script)` pair where a tracked Markdown file of a host (`files`, under `root`) names a shared script
/// to run: the host runs that script, so it is a root of the walk.
pub fn named_by_markdown<'f>(
    root: &Path,
    files: impl IntoIterator<Item = &'f str>,
) -> Result<Vec<(String, String)>, String> {
    let mut pairs = Vec::new();
    for md in files.into_iter().filter(|f| declares(f)) {
        let md = md.to_owned();
        for script in crate::materialize::scripts_named(root, std::slice::from_ref(&md))? {
            pairs.push((md.clone(), script));
        }
    }
    Ok(pairs)
}

/// Development tools, each run by a package script, a CI step, a config or a test, never by a host: `(files,
/// why)`, the files relative to `integrations/shared/`.
const DEV: [(&str, &str); 7] = [
    (
        "build-engines.mjs engine-banner.mjs engine-bundle.mjs engine-bundle-checks.mjs engine-form.mjs run-tsc.mjs",
        "`npm run build:engines` and `check:engines`: esbuild's build of the engines, its checks and its tsc runner",
    ),
    (
        "engine-checker.mjs engine-any-sites.mjs engine-clock-rule.mjs engine-source-rules.mjs engine-lint.mjs \
         ts-directives.mjs tsc-diagnostics.mjs typed-scope.mjs built-sandbox-names.mjs sandbox-program.mjs \
         engine-locate.mjs",
        "what the tsc and ESLint wrappers (`check-workflow-types.mjs`, `check-workflows-tsc.mjs`) run over the engines",
    ),
    (
        "json-object.mjs repo-root.mjs",
        "a JSON reader and the checkout's root, shared by the tools and wrappers here",
    ),
    (
        "eslint-preset.mjs complexity-rules.mjs lint-prerequisites.mjs shipped-entries.mjs mutation-floor.mjs",
        "read by the configs under `config/`: ESLint's preset and bars, Knip's and dependency-cruiser's entries, \
         Stryker's floor",
    ),
    (
        "validate-plugin.mjs laid-out.mjs",
        "`npm run check:plugin` over a laid-out delivery, which tests and the mutation workflow lay out too",
    ),
    (
        "audit-count.mjs mutation-issue.mjs mutation-score.mjs quality-delta.mjs quality-diff.mjs \
         quality-engines.mjs quality-eslint.mjs quality-measure.mjs quality-readers.mjs quality-render.mjs \
         quality-render-complexity.mjs quality-result.mjs quality-scripts.mjs quality-tally.mjs \
         quality-thresholds.mjs layout-paths.mjs",
        "CI's reports: the development audit's count, the quality-delta job and the weekly mutation run's issue",
    ),
    (
        "engine-harness.mjs sandbox-globals.mjs audit-engine-script.mjs workflow-version.mjs write-executable.mjs",
        "test support: the Workflow sandbox engines run in under Vitest, the scripted `craft audit`, the stamp reader \
         and the stub-binary writer",
    ),
];

/// The tool configs the package scripts hand their tools; paths relative to `integrations/shared/`.
const CONFIGS: [&str; 5] = [
    "config/.dependency-cruiser.mjs",
    "config/eslint.config.mjs",
    "config/knip.config.js",
    "config/stryker.config.mjs",
    "config/vitest.config.mjs",
];

/// Semgrep's rule examples (`.semgrep/child-process.yml`), scanned, never run; relative to `integrations/shared/`.
const FIXTURES: [&str; 2] = [
    "fixtures/semgrep/child-process-cjs.js",
    "fixtures/semgrep/child-process.mjs",
];

/// The files the walk starts from.
pub fn roots() -> impl Iterator<Item = String> {
    ENGINES
        .iter()
        .map(|e| format!("integrations/claude-code/src/{e}.js"))
        .chain(host_roots())
}

/// The exact files excepted: the development tools, the configs and fixtures, the wrappers `wrappers.rs` lists and
/// the built engines, which `check-engines` holds to a fresh build of their sources.
pub fn exceptions() -> impl Iterator<Item = String> {
    DEV.iter()
        .flat_map(|(files, _)| files.split_whitespace())
        .chain(CONFIGS)
        .chain(FIXTURES)
        .map(|f| format!("integrations/shared/{f}"))
        .chain(
            crate::wrappers::WRAPPERS
                .iter()
                .map(|(f, _)| (*f).to_owned()),
        )
        .chain(
            ENGINES
                .iter()
                .map(|e| format!("integrations/claude-code/workflows/{e}.js")),
        )
}

/// A file no list names that is still no module to reach: a test, or a declaration file, which holds no code.
pub fn exempt(file: &str) -> bool {
    test(file) || file.ends_with(".d.ts")
}

/// A file the repository's Vitest include patterns collect. Tests never seed the walk.
pub fn test(file: &str) -> bool {
    file.ends_with(".test.mjs")
        && [
            "integrations/shared/",
            "integrations/pi/",
            "integrations/opencode/",
        ]
        .iter()
        .any(|p| file.starts_with(p))
        && !file.split('/').any(|s| s == "node_modules")
}
