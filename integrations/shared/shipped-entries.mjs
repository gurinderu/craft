// The Node entry points that run in a consumer's repo, where no devDependency is installed:
// the Node fetcher of the released craft CLI binary, the fallback where no sh is and the module OpenCode's hook imports (integrations/shared/craft-bin.mjs), the pi extension pi loads from this package, whose tools run the review, the triage and the audit (integrations/pi/pi-extension.mjs, #504),
// and the OpenCode plugin with its TUI footer entry (plugin/tui/tui.mjs, #512), and the entry of the developer package no release publishes yet (plugin/developer.ts, #924). One list for the two configs that need it — integrations/shared/config/knip.config.js (shipped entries of its production run)
// and integrations/shared/config/.dependency-cruiser.mjs (what those entries may reach; realm @nick/craft, #145). The engines are not
// here: the Workflow tool loads them, and nothing they import remains in what it loads.
export const SHIPPED_NODE_ENTRIES = [
  'integrations/shared/craft-bin.mjs',
  'integrations/pi/pi-extension.mjs',
  'integrations/opencode/plugin/index.ts',
  'integrations/opencode/plugin/developer.ts',
  'integrations/opencode/plugin/tui/tui.mjs',
]
