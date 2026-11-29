// Behaviour of the ENGINES, executed rather than pattern-matched.
//
// Everything here was previously either untestable or pinned by a source-text tripwire. The
// difference is not cosmetic: a tripwire asserts that a line still exists, so it catches a revert
// and misses every defect that keeps the line and breaks the behaviour. Each test below fails
// against the real defect that motivated it, not against its deletion.
//
// The engines take a `path` argument and dispatch agents; nothing here touches git, the filesystem
// or the network, so these run in milliseconds and in any checkout.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  runEngine,
  filedRecord,
  engineSource,
  engineCode,
  shippedSource,
  CALL_SPEND,
  sandboxFunction,
  SANDBOX_ABSENT,
  allEngines,
  RECORD_FILING_ENGINES,
  OPTION_READING_ENGINES,
} from './engine-harness.mjs'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')

/** @typedef {import('./engine-harness.mjs').Call} Call */
/** A run's death as the harness rejects with it: the error, the trail of calls riding on it. @typedef {Error & { calls?: Call[] }} EngineDeath */

// A run where every agent is dead. The most important script in the file: an engine that renders
// dead agents as a clean result is this repo's recurring defect, and it is exactly what no
// source-text assertion can reach.
/** @type {Record<string, unknown>} */
const ALL_DEAD = {}

// `triage-findings` refuses to run without a source, and rightly so — a triage over nothing would
// report an empty plan as a clean one. Every engine gets the minimum its own contract demands and
// nothing more.
/** @type {Record<string, any>} */
const ARGS = { 'triage-findings': { pr: '60' } }
/** @param {string} engine */
const argsFor = engine => ({ ...(ARGS[engine] || {}) })

// ---- the shared rule, asserted across every engine that carries it ----------------------------
// A rule living in four files and tested in one is how "a landed record labelled lost" came to be
// fixed in adversarial-review and nowhere else, with every gate green. These iterate the list.

for (const engine of RECORD_FILING_ENGINES) {
  test(`${engine}: a lost run record is reported in the run's own output`, async () => {
    const { report, calls } = await runEngine(engine, { args: argsFor(engine), script: ALL_DEAD })
    assert.ok(
      calls.some(c => c.label === 'log-run'),
      'the engine must attempt to file a record',
    )
    // Case-insensitive on purpose, and the difference is structural rather than sloppy: three engines
    // return report markdown and render a `## ⚠️ Telemetry lost` SECTION, while adversarial-review
    // returns a structured object whose equivalent is a lowercase note in `notRun`. What must hold
    // across all four is that the lost record is surfaced and named — not that the casing matches.
    assert.match(report, /telemetry lost/i, 'a record nobody can find must be said out loud')
    assert.match(report, /the run record/, 'and must name WHICH write went missing, not just that one did')
    assert.ok(!/telemetry incomplete/i.test(report), 'a record that never landed must not be softened to "incomplete"')
  })

  test(`${engine}: a landed record whose directory was refused is NOT called lost`, async () => {
    // The logger prints a WARNING on stderr and still exits 0: the record is on disk, the run
    // directory is not folded into it. Calling that "telemetry lost" is a false alarm, and a marker
    // that cries wolf is one readers stop reading — which costs the runs where it means what it says.
    const { report } = await runEngine(engine, {
      args: argsFor(engine),
      script: {
        'log-run': {
          ok: true,
          output: [
            'wrote /store/r.json',
            'craft-log-run WARNING: --dir /tmp/elsewhere is not inside the store — record written, directory neither folded nor removed',
          ],
        },
        '*': null,
      },
    })
    // The negative has to be spelled in the wording the engine ACTUALLY uses, or it is a no-op that
    // reads as coverage. Three engines render telemetryLostSection and its "could not be confirmed"
    // count; adversarial-review returns a structured object whose note is prefixed instead. Keying
    // both on the count sentence would leave the fourth engine unchecked while the loop still
    // reported four-engine coverage — the same shape as the defects this file exists to catch.
    if (engine === 'adversarial-review') {
      assert.match(report, /⚠️ telemetry: /, 'the landed-but-degraded note carries its own prefix')
      assert.ok(!/⚠️ telemetry lost: the run directory \(the record itself landed\)/.test(report), 'and a landed record must not be prefixed as lost')
    } else {
      assert.match(report, /Telemetry incomplete/, 'a landed-but-degraded run must be distinguishable')
      assert.ok(
        !/\d+ record write\(s\)\/read\(s\) for this run could not be confirmed/.test(report),
        'a record that landed must not be counted among the unconfirmed',
      )
    }
  })

  test(`${engine}: the record it files carries the fields only the script can compute`, async () => {
    const run = await runEngine(engine, { args: argsFor(engine), script: ALL_DEAD })
    const record = filedRecord(run)
    assert.ok(record, 'the outgoing record must be recoverable from the logger prompt')
    assert.equal(record.schemaVersion, 1)
    assert.equal(record.kind, 'workflow')
    assert.equal(record.name, engine)
    assert.match(String(record.craftVersion), /^\d+\.\d+\.\d+$/, 'the version stamp rides on the record')
    assert.ok('verdict' in record, 'a record without a verdict is a run nobody can classify later')
    // engineRevision is deliberately NOT here: the script stamps it, and an engine that filled it
    // from the prompt would be reporting a revision it cannot know.
    assert.ok(!('engineRevision' in record), 'engineRevision belongs to the script, not the engine')
  })
}

// ---- two strings that must agree, and nothing else makes them ---------------------------------

test("the schema description and the prompt agree: the logger relays the script's printed lines", () => {
  // The field description is what the model steers by, and the engine reads a WARNING only off the lines the
  // script printed (realm @nick/craft, node #409). Both strings must ask for those lines verbatim; nothing but
  // this compares them. ABSOLUTE, not symmetric: a symmetric agreement passes when neither side asks, and the
  // logger then returns no lines — a landed-but-degraded run would never reach the banner.
  const REQUIRED = 'every line the command printed \\(stdout and stderr\\), verbatim'
  assert.match(
    fs.readFileSync(path.join(root, 'integrations/shared', 'run-logging.mjs'), 'utf8'),
    new RegExp(REQUIRED),
    'the schema description must ASK for the printed lines — the model steers by it',
  )
  for (const engine of RECORD_FILING_ENGINES) {
    const src = shippedSource(engine)
    assert.match(src, new RegExp(REQUIRED), `${engine}: the shipped engine's description must carry it too`)
    assert.match(src, /"ok": true, "output"/, `${engine}: and the prompt must ask for them in that same field`)
  }
})

test('every engine that files a record stamps the manifest version on it', async () => {
  const manifest = JSON.parse(fs.readFileSync(path.join(root, 'integrations', 'claude-code', '.claude-plugin', 'plugin.json'), 'utf8'))
  for (const engine of RECORD_FILING_ENGINES) {
    const run = await runEngine(engine, { args: argsFor(engine), script: ALL_DEAD })
    const record = filedRecord(run)
    assert.equal(record?.craftVersion, manifest.version, `${engine}: records must carry the released version`)
  }
})

// ---- the logger command itself, as the engine actually writes it ------------------------------

test('the logger is never resolved against the reviewed repository', async () => {
  // The reviewed repo is untrusted by construction: resolving the logger relative to it would run
  // that repository's own script with the user's privileges. The `:-.` fallback did exactly that,
  // because it resolved AFTER the `cd`. Its removal must not creep back in any engine.
  for (const engine of RECORD_FILING_ENGINES) {
    const { calls } = await runEngine(engine, { args: argsFor(engine), script: ALL_DEAD })
    const logger = calls.find(c => c.label === 'log-run')
    assert.ok(logger, `${engine}: expected a logger dispatch`)
    // What is banned is a DEFAULT PATH, not the `:-` operator: `${CLAUDE_PLUGIN_ROOT:-}` expands to
    // the empty string and is harmless, while `${CLAUDE_PLUGIN_ROOT:-.}` — or any other default —
    // silently supplies a directory, and after the `cd` that directory is the reviewed repository.
    assert.ok(
      !/\$\{CLAUDE_PLUGIN_ROOT:-[^}]/.test(logger.prompt),
      `${engine}: the plugin root must have no default path — an empty default is fine, a directory is not`,
    )
    // Anchored on the actual command line, not on `split('cd ')`: the first `cd ` in the prompt is
    // now the one inside the containment block's `$(cd <repo> && pwd -P)`, so splitting there tested
    // three lines that mention no logger at all — an assertion with no subject. Reintroducing the
    // original vulnerability left it green.
    const cdLine = logger.prompt.split('\n').find(l => /^cd .*&& node /.test(l)) || ''
    assert.ok(cdLine, `${engine}: expected the cd-into-repo command line`)
    assert.match(cdLine, /node "\$CRAFT_LOGGER"/, `${engine}: the logger must be run from the variable resolved before the cd`)
    assert.ok(!/craft-log-run\.mjs/.test(cdLine), `${engine}: no path may be resolved on the command line that has already cd'd into the reviewed repository`)
    // Both, not either: an alternation whose branches are both true today cannot tell you which one
    // regressed. The variable is assigned first and the env var carries the hard `:?` abort, and the
    // two are separate properties — the assignment is what puts resolution BEFORE the `cd`, the `:?`
    // is what refuses to guess a path rather than falling back to the reviewed repository.
    assert.match(logger.prompt, /CRAFT_LOGGER=/, `${engine}: the logger path must be assigned before any cd`)
    // No alternation with the PRE-FIX spelling: `|CLAUDE_PLUGIN_ROOT:\?` kept this test green
    // through a full revert of the branch, and this is the file's only cross-engine guard on the
    // logger command. A branch that can only be satisfied by the old shape is not a fallback, it is
    // a blind spot.
    assert.match(
      logger.prompt,
      /craft-log-run FAILED[^\n]*refusing to resolve against the reviewed repository/,
      `${engine}: an unresolvable logger must refuse by name, not fall back`,
    )
  }
})

test('the record is staged through a per-run temp file, removed after, exit code carried', async () => {
  // A fixed /tmp path is an arbitrary-overwrite primitive on a shared box (cat > follows a symlink)
  // and, with craft's own fan-out, one run files another's record under its identity.
  for (const engine of RECORD_FILING_ENGINES) {
    const { calls } = await runEngine(engine, { args: argsFor(engine), script: ALL_DEAD })
    const p = /** @type {Call} */ (calls.find(c => c.label === 'log-run')).prompt
    assert.match(p, /mktemp/, `${engine}: staging must be per-run`)
    assert.ok(!/\/tmp\/craft-rec\.json/.test(p), `${engine}: the fixed staging path must be gone`)
    assert.match(p, /CRAFT_RC=\$\?[\s\S]*rm -f[\s\S]*exit \$CRAFT_RC/, `${engine}: the exit code must survive the cleanup`)
  }
})

// ---- the harness's own fidelity, asserted rather than assumed --------------------------------
// A stub that is wrong in the permissive direction is the worst outcome available here: tests go
// green on an engine that would fail in production. These pin the two contracts the engines lean on.

test('every engine on disk is claimed by a roster — none may be forgotten', () => {
  // The rosters are derived, and this is what makes deriving them worth anything: a new engine that
  // neither files a record nor reads options is almost certainly one of the two with a forgotten
  // wire-up, and it must fail here rather than be quietly excluded from every shared assertion.
  // Twice on this branch a fix reached the engines a hand-written list named and missed the rest.
  const claimed = new Set([...RECORD_FILING_ENGINES, ...OPTION_READING_ENGINES])
  const orphans = allEngines().filter(e => !claimed.has(e))
  assert.deepEqual(orphans, [], 'every workflow must be reachable by the shared assertions')
  assert.ok(allEngines().length >= 3, 'and the engine list must actually have been read from disk')

  // Being claimed by SOME roster is not enough, and this is the escape that survived the previous
  // round: an engine filing records through its own `fileRun()` wrapper is claimed by the option
  // roster, satisfies the orphan check, and is silently absent from every shared record-filing
  // assertion. So the question is asked of the thing that cannot be renamed away — an engine that
  // writes a record must invoke the logger script, whatever it calls its own wrapper. Its `whenToUse` is
  // left out: that text is advice to the launcher (the post-run enrich-cost step, realm @nick/craft,
  // node #403), and naming the script there files nothing.
  const outsideWhenToUse = (/** @type {string} */ e) => engineCode(e).replace(/whenToUse: '(?:[^'\\]|\\.)*'/, '')
  const filesSomehow = allEngines().filter(e => /craft-log-run/.test(outsideWhenToUse(e)))
  assert.deepEqual(
    filesSomehow.sort(),
    [...RECORD_FILING_ENGINES].sort(),
    'an engine that invokes the logger must be in the record-filing roster, whatever it names its wrapper',
  )
})

// The SAME completeness discipline the roster orphan check applies to record-filing and option-reading,
// applied to the defensive property this branch exists for: a run whose budget died mid-flight must
// never render as a clean approval. That property is pinned per carrier, and the carriers are spread by
// LITERAL engine name across two files — the exhaustion suite walls the audit and
// triage-findings, review's carrier is the driver's own engine test. Nothing derives allEngines() to check
// the spread is complete, so a new engine dropped into workflows/ would silently have ZERO exhaustion
// coverage while every other shared roster still counted it. This guard closes that: a new engine must
// be consciously placed here — walled by a budget-death pin, or excused with a reason — or it reddens
// by name, exactly as an unclaimed engine reddens at the roster check above.
//
// engine -> the file whose runEngine() budget wall drives its budget death. GROUNDED below: the named
// file must actually wall that engine, so an entry cannot claim a coverage the file does not carry.
const BUDGET_DEATH_PINNED = {
  audit: 'engine-budget-exhaustion.test.mjs',
  review: 'cli-review-engine.test.mjs',
  'triage-findings': 'engine-budget-exhaustion.test.mjs',
}

// engine -> why it carries no budget wall of its own. A thin delegator has no verdict to render as
// clean: its only substantive dispatch is the nested review, and the site catches ONLY the
// name-resolution refusal (for its fallback), so a budget throw on that single dispatch propagates
// uncaught and fails the run closed. GROUNDED below: an excused engine must genuinely delegate through
// nestedWorkflow, so a real engine with its own verdict cannot be waved past with a sentence.
/** @type {Record<string, string>} */
const BUDGET_DEATH_EXCUSED = {}

test('every engine on disk has its budget-death behaviour pinned or excused — none may be forgotten', () => {
  const claimed = new Set([...Object.keys(BUDGET_DEATH_PINNED), ...Object.keys(BUDGET_DEATH_EXCUSED)])
  const orphans = allEngines().filter(e => !claimed.has(e))
  assert.deepEqual(orphans, [], 'a new engine must be walled by a budget-death pin or explicitly excused with a reason — never silently uncovered')
  assert.ok(allEngines().length >= 3, 'and the engine list must actually have been read from disk')

  // No engine may be BOTH pinned and excused, and no map key may name an engine that no longer exists:
  // a stale entry keeps the orphan check green while pointing at nothing.
  const both = Object.keys(BUDGET_DEATH_PINNED).filter(e => e in BUDGET_DEATH_EXCUSED)
  assert.deepEqual(both, [], 'an engine is either pinned or excused, never both')
  const onDisk = new Set(allEngines())
  const stale = [...claimed].filter(e => !onDisk.has(e))
  assert.deepEqual(stale, [], 'every map entry must name an engine that exists on disk')

  // Grounding the pins: the file each entry names must actually drive that engine under a budget wall —
  // a `runEngine('<engine>', { … budgetTotal … })` call — not merely mention it in an unwalled control.
  // This is the escape the roster guard closes in its own way: a claim of coverage the carrier lacks.
  for (const [engine, file] of Object.entries(BUDGET_DEATH_PINNED)) {
    const src = fs.readFileSync(path.join(root, 'integrations/shared', file), 'utf8')
    const esc = engine.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    assert.match(
      src,
      new RegExp(`runEngine\\(\\s*'${esc}'[^\\n]*budgetTotal`),
      `${engine}: ${file} must actually wall it under a budget — a pin that names no wall pins nothing`,
    )
  }

  // Grounding the excuses: an excused engine must genuinely reach its work through nestedWorkflow, so a
  // full engine with its own verdict path cannot be excused with prose.
  for (const engine of Object.keys(BUDGET_DEATH_EXCUSED)) {
    assert.match(engineSource(engine), /nestedWorkflow/, `${engine}: excused as a thin delegator, so it must actually delegate through nestedWorkflow`)
  }
})

test('every engine understands the key=value form its own invocation line advertises', async () => {
  // Measured live before this was fixed: `review` launched with `base=v0.17.0` reviewed one
  // uncommitted file on the working tree instead of the 23-commit range, and reported a verdict that
  // read exactly like a requested one. Only `review` even attempted to normalize a string; the other
  // three took their defaults from a string arg without a word. The option most worth losing quietly
  // is the one that decides WHICH diff gets reviewed.
  for (const engine of OPTION_READING_ENGINES) {
    const { calls, logs } = await runEngine(engine, {
      args: engine === 'triage-findings' ? 'pr=60 base=v0.17.0' : 'base=v0.17.0',
      script: ALL_DEAD,
    })
    // Shared across all four: the string form is UNDERSTOOD, the repair is said out loud, and the
    // VALUE LANDS. Asserting only the warning text was the hole that let the real defect ship green —
    // the guard had been rewritten to read the normalized object while the value was still read from
    // the raw `args`, so a string arg produced the literal "undefined" in the scout's prompt. Each
    // engine is asserted through the option IT has, which is not the same word everywhere; that is a
    // reason to name them, not a reason to assert nothing.
    assert.ok(
      logs.some(l => /key=value/.test(l)),
      `${engine}: the repair must be said out loud — a silently repaired arg teaches the next caller nothing`,
    )
    assert.ok(!logs.some(l => /ALL options ignored/.test(l)), `${engine}: the key=value form must not fall through to the drop-everything path`)
    // Narrow on purpose: a bare "undefined" is ordinary English in these prompts (a Miri prompt asks
    // about undefined behavior). What cannot appear is an option INTERPOLATED as undefined —
    // quoted, backticked, or introduced by the word that precedes a value — which is the exact shape
    // the defect took: "1. Resolve the diff base. Use `undefined`."
    const prompts = calls.map(c => c.prompt).join('\n')
    assert.ok(
      !/[`'"]undefined[`'"]|=\s*undefined\b|\bUse undefined\b/.test(prompts),
      `${engine}: an option was interpolated as undefined — the value was read from the raw args, not the normalized object`,
    )
  }
})

test('the option each engine actually has lands in the prompt that uses it', async () => {
  // Named per engine because the word differs: adversarial-review called it `diffBase`, triage-findings has no
  // diff to base and takes `pr` instead. Naming the options is a page of work; not naming them is how
  // "undefined" reached a scout prompt.
  // triage-findings hands its options to the craft binary's start, so it gets the binary first: its fetch answers.
  const GOT_BINARY = { 'step:resolve': { exitCode: 0, stdout: 'root=/p\nbin=/b/craft\n', stderr: '' } }
  /** @type {[string, string, RegExp, Record<string, unknown>][]} */
  const cases = [['triage-findings', 'pr=60', /--pr '60'/, GOT_BINARY]]
  for (const [engine, argString, expected, script] of cases) {
    const { calls } = await runEngine(engine, { args: argString, script })
    const prompts = calls.map(c => c.prompt).join('\n')
    assert.match(prompts, expected, `${engine}: the value passed as ${argString} must reach an agent`)
  }
})

test('prose passed as args is dropped loudly, never turned into flags', async () => {
  // The parser's own trap: a bare word became a flag, so a pasted sentence would have invented
  // options nobody wrote — an invented `strict` or `fresh` changes what the run does.
  const { logs } = await runEngine('review', { args: 'please review the release diff', script: ALL_DEAD })
  assert.ok(
    logs.some(l => /unrecognized string/.test(l)),
    'prose must be reported as dropped',
  )
})

// ---- the budget gate, pinned where it lives ----------------------------------------------------
// The harness's own contract: an exhausted budget refuses every later dispatch, and the refusal is
// INERT — recorded, but answering no script key and spending nothing. The end-to-end exhaustion
// tests (review-budget-exhaustion.test.mjs) lean on all of that; here each property is asserted
// directly, so a regression in the gate fails as a harness failure and not as a confusing
// engine-level failure two files away.

test('harness: the budget wall lands by arithmetic and refuses inertly', async () => {
  let answered = 0
  const K = 2
  const run = await runEngine('review', {
    args: {},
    script: {
      '*': () => {
        answered += 1
        return null
      },
    },
    budgetTotal: K * CALL_SPEND,
  })
  assert.equal(
    run.calls.findIndex(c => c.threw),
    K,
    `exactly ${K} dispatches fit under ${K}×CALL_SPEND — the wall lands by arithmetic, not by drift`,
  )
  assert.ok(run.calls.length > K, 'the engine keeps dispatching into the wall, so the refusal shape below is actually exercised')
  for (const c of run.calls.slice(K)) {
    assert.equal(c.threw, 'budget exhausted', `every dispatch past the wall is refused (got '${c.label}')`)
    assert.equal(c.key, null, 'a refusal answers no script key')
    assert.equal(c.result, undefined, 'and carries no result')
  }
  assert.equal(answered, K, 'the script is consulted once per ANSWERED call — a refusal must not consume an entry')
  // budget.spent() staying at the wall across refusals is pinned in review-budget-exhaustion.test.mjs
  // (record.outputTokens), where refusals actually precede the record build.
})

// The death tests below drive `review`, whose first dispatch is the service agent that resolves the binary
// (`step:resolve`): a throw there escapes the engine after its one retry, so the escaping error and its trail are
// what each asserts on. No engine nests a workflow any more, so these pin the agent surface alone.
const RESOLVED = { exitCode: 0, stdout: 'root=/p\nbin=/b/craft\n', stderr: '' }

test('harness: a dispatch that dies mid-flight spends and stays in the trail', async () => {
  // The spend model, exercised on its death path: a DISPATCHED call spends and is recorded whether
  // its answer resolves or throws — a live call burns tokens before it dies, so a death refunds
  // nothing — and the record says it died, with the throw's own reason. Before this, a scripted
  // throw escaped before both the spend and the record: the budget and the trail disagreed, and the
  // dying dispatch was the one entry the trail did not contain.
  const script = {
    'step:resolve': () => {
      throw new Error('resolve agent blew up')
    },
  }
  const err = await runEngine('review', { args: {}, script }).then(
    () => null,
    (/** @type {unknown} */ e) => /** @type {EngineDeath} */ (e),
  )
  assert.ok(err, 'the run must reject')
  const trail = err.calls || []
  const at = trail.findIndex((/** @type {Call} */ c) => c.label === 'step:resolve')
  assert.ok(at >= 0, 'the throwing agent dispatch must be recorded — a death is not an unmade call')
  assert.equal(/** @type {Call} */ (trail[at]).threw, 'resolve agent blew up', "an agent death carries the throw's own reason")
  assert.equal(/** @type {Call} */ (trail[at]).result, undefined, 'a dispatch that died has no result')

  // The spend half, by wall arithmetic: the dying dispatch spent, so a wall placed right after it refuses the retry.
  const walled = await runEngine('review', { args: {}, script, budgetTotal: (at + 1) * CALL_SPEND }).then(
    () => null,
    (/** @type {unknown} */ e) => /** @type {EngineDeath} */ (e),
  )
  assert.ok(walled, 'the walled run must reject')
  assert.equal(
    (walled.calls || []).findIndex((/** @type {Call} */ c) => c.threw === 'budget exhausted'),
    at + 1,
    'the wall lands by arithmetic over ALL dispatched calls — a death that spent nothing would land it one call late',
  )
})

test('harness: a frozen escaping error still escapes as itself — bookkeeping must not replace the death', async () => {
  // `err.calls = calls` runs in strict mode: on a frozen error the assignment itself throws, and
  // the promise then rejects with a TypeError about property assignment instead of the engine's
  // actual death — a swallowed-and-replaced error on the very path built to preserve failure
  // evidence. The trail is lost in that case (the error has nowhere writable to put it); the death
  // must not be.
  const err = await runEngine('review', {
    args: {},
    script: {
      'step:resolve': () => {
        /** @type {Error} */
        const frozen = Object.freeze(new Error('frozen death'))
        throw frozen
      },
    },
  }).then(
    () => null,
    (/** @type {unknown} */ e) => /** @type {EngineDeath} */ (e),
  )
  assert.ok(err, 'the run must reject')
  assert.match(err.message, /frozen death/, "the escaping error is the script's own, not a TypeError from the trail attachment")
})

test('harness: an ASYNC scripted death is recorded at the dispatch that died', async () => {
  // The agent surface used to evaluate a scripted answer WITHOUT awaiting it: an async entry that
  // rejects left `threw` unset and parked the raw rejected Promise in `call.result`, so the trail
  // showed a completed-looking call for the dispatch that actually killed the run — the exact
  // mislocated-death defect err.calls exists to prevent.
  const err = await runEngine('review', {
    args: {},
    script: {
      'step:resolve': async () => {
        throw new Error('async agent death')
      },
    },
  }).then(
    () => null,
    (/** @type {unknown} */ e) => /** @type {EngineDeath} */ (e),
  )
  assert.ok(err, 'the run must reject')
  const died = (err.calls || []).find((/** @type {Call} */ c) => c.label === 'step:resolve')
  assert.ok(died, 'the throwing dispatch must be recorded — a death is not an unmade call')
  assert.equal(died.threw, 'async agent death', 'an async rejection on the agent surface is a death, not an answered call')
  assert.equal(died.result, undefined, 'a dispatch that died has no result — not a rejected Promise object')
})

test('harness: a resolved async scripted answer lands in the trail as its value, not as a Promise', async () => {
  // The other half of the unawaited-answer hole: even a RESOLVING async entry parked a Promise in
  // `call.result`, so every assertion over the trail compared against an opaque object and the
  // engine saw the value only because promise resolution happens to unwrap it downstream.
  const { calls } = await runEngine('review', {
    args: {},
    script: { 'step:resolve': async () => RESOLVED },
  })
  const resolve = calls.find(c => c.label === 'step:resolve')
  assert.ok(resolve, 'the async-answered dispatch must be recorded')
  assert.ok(!(resolve.result instanceof Promise), 'the trail carries values — a Promise in result is unassertable')
  assert.equal(/** @type {any} */ (resolve.result)?.stdout, RESOLVED.stdout, 'and the value is the resolved one')
})

test('harness: a scripted FUNCTION throw still carries the trail — typeof "function" is not "object"', async () => {
  // The .catch that attaches `err.calls` guarded on `typeof err === 'object'`, so a thrown function
  // — writable like any object — escaped with no trail, and a consumer reading `e.calls || []`
  // failed over an empty trail with a message blaming the engine instead of naming the loss.
  const bomb = () => {}
  bomb.message = 'function death'
  // Thrown as what it is to the engine: an unknown value, not an Error.
  /** @type {unknown} */
  const thrown = bomb
  /** @type {any} */
  const err = await runEngine('review', {
    args: {},
    script: {
      'step:resolve': () => {
        throw thrown
      },
    },
  }).then(
    () => null,
    (/** @type {unknown} */ e) => e,
  )
  assert.equal(err, bomb, "the escaping value is the script's own throw")
  assert.ok(Array.isArray(/** @type {any} */ (err).calls), 'the trail must ride on it — a function accepts properties like any object')
  assert.ok(
    /** @type {any} */ (err).calls.some((/** @type {Call} */ c) => c.label === 'step:resolve'),
    'and must contain the fatal dispatch',
  )
})

test('harness: a death with an empty message still reads as a death — threw is never falsy', async () => {
  // Every consumer of the trail filters by truthiness (`calls.filter(c => c.threw)`,
  // `findIndex(c => c.threw)`), so `threw: ''` — what `String(err?.message ?? err)` yields for
  // `new Error('')` — made an empty-message death indistinguishable from a live, still-in-flight
  // dispatch: the one-entry-the-trail-did-not-contain hole, back for one input shape.
  const err = await runEngine('review', {
    args: {},
    script: {
      'step:resolve': () => {
        throw new Error('')
      },
    },
  }).then(
    () => null,
    (/** @type {unknown} */ e) => /** @type {EngineDeath} */ (e),
  )
  assert.ok(err, 'the run must reject')
  const fatal = (err.calls || []).find((/** @type {Call} */ c) => c.label === 'step:resolve')
  assert.ok(fatal, 'the fatal dispatch must be in the trail')
  assert.ok(fatal.threw, 'the death marker must be truthy — every trail consumer filters by it')
  assert.equal(fatal.threw, 'died with no message', 'and names its own emptiness rather than hiding it')
})

test('the harness shadows every global the sandbox lacks, so an engine reaching for one fails as it would live', async () => {
  assert.deepEqual(SANDBOX_ABSENT, ['TextEncoder', 'TextDecoder', 'process', 'require', 'performance'])
  const seen = await sandboxFunction(`return [${SANDBOX_ABSENT.map(n => `typeof ${n}`).join(', ')}]`)()
  assert.deepEqual(
    seen,
    SANDBOX_ABSENT.map(() => 'undefined'),
  )
  await assert.rejects(sandboxFunction('return new TextEncoder()')(), TypeError)
})

test('the harness shadows the clock and randomness the sandbox throws on, and nothing else of Date or Math', async () => {
  for (const read of ['Date.now()', 'Math.random()', 'Date()', 'new Date()', 'new Date(...[])']) {
    await assert.rejects(sandboxFunction(`return ${read}`)(), /the Workflow sandbox throws on reading the clock/, read)
  }
  await assert.rejects(sandboxFunction('const { now } = Date; return now()')(), /the Workflow sandbox throws/, 'an alias reaches the same shadow')
  const fine = await sandboxFunction(
    'const d = new Date(0); return [d instanceof Date, d.toISOString(), Date.parse("1970-01-01T00:00:00Z"), Date.UTC(1970, 0), Math.max(1, 2), Math.PI > 3]',
  )()
  assert.deepEqual(fine, [true, '1970-01-01T00:00:00.000Z', 0, 0, 2, true])
  assert.equal(typeof Date.now(), 'number', "the shadow is the engine's alone: the test process keeps its clock")
})
