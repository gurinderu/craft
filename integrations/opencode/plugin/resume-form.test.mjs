// The binary's resume line rewritten into the tool call that does it: each kind's tool, `run` alone (the review's
// `args`), a run directory holding a quote unquoted; anything else in the answer as it was.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { flagWords } from '../../shared/craft-run.mjs'
import { inToolForm } from './resume-form.ts'

test("each kind's resume line becomes its tool called again, and the rest of the answer is kept", () => {
  assert.equal(
    inToolForm("Triage stopped: x.\n\nTo resume: `craft triage run --backend opencode --run '/r/a b'`."),
    'Triage stopped: x.\n\nTo resume: the `triage-findings` tool again with `run` set to `/r/a b` alone.',
  )
  assert.equal(
    inToolForm("To read what it left: `craft audit run --backend opencode --run '/r/it'\\''s'`."),
    "To read what it left: the `audit` tool again with `run` set to `/r/it's` alone.",
  )
  assert.equal(
    inToolForm("Resume with this command again, `craft review run --backend opencode --run '/r'`."),
    "Resume with the `review` tool again with `args` set to `--run '/r'`.",
  )
  // The review's args are read back by flagWords: a run directory holding a quote or a space comes back whole.
  for (const dir of ["/r/it's", '/r/a b', `/r/"x" 'y'`]) {
    const said = inToolForm(`this command again, \`craft review run --backend opencode --run '${dir.replaceAll("'", "'\\''")}'\``)
    const args = /`args` set to `(.*)`$/.exec(said)?.[1] ?? ''
    assert.deepEqual(flagWords(args), ['--run', dir], said)
  }
  for (const kept of ['The plan is /r/plan.json.', "`craft triage run --backend codex --run '/r'`"]) assert.equal(inToolForm(kept), kept)
})
