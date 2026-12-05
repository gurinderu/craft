// The binary's resume line rewritten into the tool call that does it, on each host: each kind's tool, `run` alone (the
// review's `args`), a run directory holding a quote unquoted; anything else in the answer, and another host's line, as
// it was.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { flagWords } from './craft-run.mjs'
import { inToolForm } from './craft-run-resume.mjs'

/** The binary's line for `kind` on `host`, its run directory quoted for sh. @param {string} kind @param {string} host @param {string} dir */
const line = (kind, host, dir) => `\`craft ${kind} run --backend ${host} --run '${dir.replaceAll("'", "'\\''")}'\``

test("on OpenCode each kind's resume line becomes its tool called again, and the rest of the answer is kept", () => {
  assert.equal(
    inToolForm("Triage stopped: x.\n\nTo resume: `craft triage run --backend opencode --run '/r/a b'`.", 'opencode'),
    'Triage stopped: x.\n\nTo resume: the `triage-findings` tool again with `run` set to `/r/a b` alone.',
  )
  assert.equal(
    inToolForm("To read what it left: `craft audit run --backend opencode --run '/r/it'\\''s'`.", 'opencode'),
    "To read what it left: the `audit` tool again with `run` set to `/r/it's` alone.",
  )
  assert.equal(
    inToolForm("Resume with this command again, `craft review run --backend opencode --run '/r'`.", 'opencode'),
    "Resume with the `review` tool again with `args` set to `--run '/r'`.",
  )
  for (const kept of ['The plan is /r/plan.json.', "`craft triage run --backend codex --run '/r'`"]) assert.equal(inToolForm(kept, 'opencode'), kept)
})

test("on pi each kind's resume line becomes craft_review, craft_triage or craft_audit called again", () => {
  assert.equal(
    inToolForm(`To read what it left: ${line('audit', 'pi', '/home/u/.craft/runs/cli/1-2')}.`, 'pi'),
    'To read what it left: the `craft_audit` tool again with `run` set to `/home/u/.craft/runs/cli/1-2` alone.',
  )
  assert.equal(
    inToolForm(`Triage stopped: the usage limit.\n\nTo resume: ${line('triage', 'pi', "/r/it's")}.`, 'pi'),
    "Triage stopped: the usage limit.\n\nTo resume: the `craft_triage` tool again with `run` set to `/r/it's` alone.",
  )
  assert.equal(
    inToolForm(`Resume with this command again, ${line('review', 'pi', '/r')}.`, 'pi'),
    "Resume with the `craft_review` tool again with `args` set to `--run '/r'`.",
  )
  const opencode = `To resume: ${line('audit', 'opencode', '/r')}.`
  assert.equal(inToolForm(opencode, 'pi'), opencode, "another host's line is kept")
  assert.equal(inToolForm(line('audit', 'pi', '/r'), 'opencode'), line('audit', 'pi', '/r'))
})

test("the review's args are read back by flagWords: a run directory holding a quote or a space comes back whole", () => {
  for (const host of /** @type {const} */ (['opencode', 'pi'])) {
    for (const dir of ["/r/it's", '/r/a b', `/r/"x" 'y'`]) {
      const said = inToolForm(`this command again, ${line('review', host, dir)}`, host)
      const args = /`args` set to `(.*)`$/.exec(said)?.[1] ?? ''
      assert.deepEqual(flagWords(args), ['--run', dir], said)
    }
  }
})

test("the flags a resume is given again ride along: each the tool's argument of its name, or kept as the command", () => {
  const flagged = (/** @type {string} */ kind, /** @type {string} */ host, /** @type {string} */ flags) => line(kind, host, '/r').replace(/`$/, `${flags}\``)
  assert.equal(
    inToolForm(`To resume it: ${flagged('audit', 'pi', " --models 'm' --thinking 'low'")}.`, 'pi'),
    'To resume it: the `craft_audit` tool again with `run` set to `/r`, `models` set to `m` and `thinking` set to `low`.',
  )
  assert.equal(
    inToolForm(flagged('triage', 'pi', " --concurrency '2'"), 'pi'),
    'the `craft_triage` tool again with `run` set to `/r` and `concurrency` set to `2`',
  )
  const hostBin = flagged('audit', 'pi', " --models 'm' --host-bin '/bin/pi'")
  assert.equal(inToolForm(hostBin, 'pi'), hostBin, 'a flag the tool does not take keeps the command')
  assert.equal(inToolForm(flagged('triage', 'opencode', " --thinking 'low'"), 'opencode'), flagged('triage', 'opencode', " --thinking 'low'"))
  const review = inToolForm(`this command again, ${flagged('review', 'pi', " --models 'a b' --host-bin '/x/it'\\''s'")}`, 'pi')
  const args = /`args` set to `(.*)`$/.exec(review)?.[1] ?? ''
  assert.deepEqual(flagWords(args), ['--run', '/r', '--models', 'a b', '--host-bin', "/x/it's"], review)
})
