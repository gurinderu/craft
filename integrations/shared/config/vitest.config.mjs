import { defineConfig } from 'vitest/config'

// The unit tests run on Vitest, a devDependency only: nothing shipped imports it (realm `@nick/craft`, #140, #124).
// A content/ prompt template is imported as its raw text, as the engine build's text loader inlines it.
const contentText = {
  name: 'craft-content-text',
  enforce: /** @type {const} */ ('pre'),
  /** @param {string} code @param {string} id */
  transform(code, id) {
    return id.endsWith('.md') ? { code: `export default ${JSON.stringify(code)}`, map: null } : null
  },
}

export default defineConfig({
  plugins: [contentText],
  test: {
    // Explicit, not Vitest's default `**/*.test.*`: agent worktrees under .claude/worktrees/ carry whole
    // copies of integrations/shared/ and would be collected a second time from the main checkout.
    include: ['integrations/shared/**/*.test.mjs', 'integrations/pi/**/*.test.mjs', 'integrations/opencode/**/*.test.mjs'],
    exclude: ['**/node_modules/**'],
    // A test or hook that waits forever ends as a named red test instead of holding the gate. The limit is there to
    // end a hang, not to judge speed: a slow test has taken six minutes on a loaded machine (realm `@nick/craft`, #983).
    // It cannot end one stuck in synchronous code, which never lets the timer fire.
    testTimeout: 600_000,
    hookTimeout: 600_000,
  },
})
