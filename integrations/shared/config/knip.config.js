// Knip: unused files, exports and dependencies across both deliveries.
//
// The engines (integrations/claude-code/src/*.js, shipped as the generated integrations/claude-code/workflows/*.js) are loaded by the harness's Workflow
// tool, not imported. Each imports its integrations/shared/ code and is read as written (realm @nick/craft, #210).
//
// Run it twice. `knip` counts tests as users, and is blind to the exports of any module a test
// names with `new URL('./x.mjs', import.meta.url)` (Knip takes that as a whole-module reference).
// `knip --production` drops tests and checks what the shipped entries (marked `!`) reach.
import { SHIPPED_NODE_ENTRIES } from '../shipped-entries.mjs'

const PLUGIN = 'integrations/opencode/plugin/'

export default {
  // An export also used in its own module is surplus `export`, not dead code: not worth a red gate.
  ignoreExportsUsedInFile: true,
  // `npm run gate` calls just, the gate's runner: a system tool (the dev shell, CI's setup-just), never an npm package.
  ignoreBinaries: ['just'],
  eslint: { config: ['integrations/shared/config/eslint.config.mjs'] },
  vitest: { config: ['integrations/shared/config/vitest.config.mjs'] },
  workspaces: {
    '.': {
      // opencode-install.test.mjs uses the POSIX mkfifo utility to create a real named pipe.
      ignoreBinaries: ['mkfifo'],
      entry: [
        'integrations/claude-code/src/*.js!',
        // integrations/shared/craft-log-run.mjs (run by the engines through a shell line they build at runtime): not
        // imported. The list is shared with integrations/shared/config/.dependency-cruiser.mjs.
        ...SHIPPED_NODE_ENTRIES.filter(p => !p.startsWith(PLUGIN)).map(p => `${p}!`),
        // Run by CI's quality-delta job and by hand (AGENTS.md, "Commands"): a signal, not a gate. CI-only
        // with every devDependency installed, so not a consumer-side entry (integrations/shared/shipped-entries.mjs).
        'integrations/shared/quality-delta.mjs!',
        'integrations/shared/audit-count.mjs!',
        // Run by the weekly mutation workflow's failure steps (.github/workflows/mutation.yml), CI-only like
        // the one above: not imported, and production mode does not read the workflows.
        'integrations/shared/mutation-issue.mjs!',
        // The gate's own checkers (CI workflow, package.json scripts).
        'integrations/shared/check-*.mjs!',
        // The floor file's form, imported by integrations/shared/config/stryker.config.mjs — a file knip's Stryker plugin
        // reads only outside production mode, so its import is not followed there.
        'integrations/shared/mutation-floor.mjs!',
        // The engine build (`npm run build:engines`, the gate's check:engines): run, not imported.
        'integrations/shared/build-engines.mjs!',
        // The Claude Code plugin manifest validated on a materialized copy (`npm run check:plugin`): run, not imported.
        'integrations/shared/validate-plugin.mjs!',
        // The release job's symlink-free Claude Code branch (.github/workflows/release-please.yml): run, not imported
        // there; validate-plugin imports its materialize.
        'integrations/shared/materialize-claude-code.mjs!',
        // The release job's OpenCode 2.x package (.github/workflows/opencode-plugin.yml): run, not imported.
        'integrations/shared/materialize-opencode.mjs!',
        // The lint gate's prerequisite check, imported by integrations/shared/config/eslint.config.mjs — a file knip's ESLint plugin
        // reads only outside production mode, so its import is not followed there.
        'integrations/shared/lint-prerequisites.mjs!',
        // The fail-closed preset lookup, imported by integrations/shared/config/eslint.config.mjs for the same reason.
        'integrations/shared/eslint-preset.mjs!',
      ],
      project: [
        'integrations/shared/*.mjs!',
        'integrations/pi/*.mjs!',
        'integrations/claude-code/src/*.js!',
        // Test infrastructure without a .test name: only tests reach it, by design.
        '!integrations/shared/engine-harness.mjs!',
        '!integrations/shared/sandbox-globals.mjs!',
        '!integrations/shared/logger-replay.mjs!',
        '!integrations/shared/binary-filing-replay.mjs!',
        '!integrations/shared/write-executable.mjs!',
        // The launch-side memory reading the triage engine ran, kept for the tests of memory-recall.mjs's rules.
        '!integrations/shared/memory-recall-launch.mjs!',
        // The scripted `craft audit` the audit engine's tests drive.
        '!integrations/shared/audit-engine-script.mjs!',
        // The record-filing and stamp readers the tests read engines with; the gate's own are cli/xtask's.
        '!integrations/shared/workflow-version.mjs!',
      ],
      // pi supplies its TUI module to the extensions it loads (integrations/pi/pi-extension.mjs, integrations/pi/pi-tui.d.ts; realm
      // @nick/craft, node #504): no dependency of this repository.
      ignoreDependencies: ['@earendil-works/pi-tui'],
    },
    'integrations/opencode/plugin': {
      // Loaded by opencode from plugins/craft-rust (integrations/opencode/install.sh links it there), not imported.
      entry: SHIPPED_NODE_ENTRIES.filter(p => p.startsWith(PLUGIN)).map(p => `${p.slice(PLUGIN.length)}!`),
      project: ['**/*.{ts,mjs,js}!'],
      // light-agent.test.mjs uses the POSIX mkfifo utility to create a real named pipe.
      ignoreBinaries: ['mkfifo'],
      // Pinned exactly beside @opencode-ai/plugin on purpose, though nothing imports it directly
      // (realm @nick/craft, node #124).
      // The UI modules OpenCode 2.x supplies to the TUI plugin it loads (tui/tui.mjs, opentui.d.ts; realm @nick/craft,
      // node #512): no dependency of this plugin.
      ignoreDependencies: ['@opencode-ai/sdk', '@opentui/solid', 'solid-js'],
    },
  },
}
