// The drivers' cleaner spells what the binary's `visible` spells, the same way (cli/crates/craft-store/src/plain_tests.rs,
// `a_repository_path_is_shown_with_every_control_spelled_and_nothing_dropped`; realm @nick/craft, node #884).
import { test } from 'vitest'
import assert from 'node:assert/strict'

import { visible, visibleLines } from './visible-text.mjs'

test('a repository path is shown with every control spelled and nothing dropped, as the binary spells it', () => {
  assert.equal(visible('a\u001b]52;c;cHduZWQ=\u0007b'), String.raw`a\u001b]52;c;cHduZWQ=\u0007b`)
  assert.equal(visible('x\u001b[2J.rs'), String.raw`x\u001b[2J.rs`)
  assert.equal(visible('ok\rApprove'), String.raw`ok\u000dApprove`)
  assert.equal(visible('b\n## Verdict\tx'), String.raw`b\u000a## Verdict\u0009x`)
  assert.equal(visible('\u202egnp.rs\u009b\u007f'), String.raw`\u202egnp.rs\u009b\u007f`)
  assert.equal(visible('\u{e0041}\ufeff\u200b'), String.raw`\udb40\udc41\ufeff\u200b`)
  assert.equal(visible('src/é 😀\u200d\u200c.rs'), 'src/é 😀\u200d\u200c.rs')
  assert.equal(visibleLines('one\u001b[2J\ntwo\r'), 'one\\u001b[2J\ntwo\\u000d')
})
