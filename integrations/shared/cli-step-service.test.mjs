// Direct unit tests for cli-step-service.mjs: service step prompts, binary/root scripts, serviceOf, and serveWith.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { RUN_SCHEMA, locatePrompt, resolvePrompt, rootPrompt, serveWith, serviceOf, servicePrompt } from './cli-step-service.mjs'
import { SERVICE_AGENT_TYPE } from './service-agent.mjs'

test('servicePrompt, resolvePrompt, locatePrompt, and rootPrompt format the expected shell and stdout contract', () => {
  const plain = servicePrompt('echo hi')
  assert.ok(plain.startsWith('echo hi\n\nReturn {exitCode, stdout, stderr}:'))
  assert.ok(plain.includes('stdout is one JSON value the caller parses:'))

  const custom = servicePrompt('echo hi', 'two lines,')
  assert.ok(custom.includes('stdout is two lines, the caller parses:'))

  const resolved = resolvePrompt({ craftBin: null, craftRoot: '/p/craft', repo: '/work/repo' }, '0.40.1')
  assert.ok(resolved.includes('grep -q \'^version=0.40.1 \' "$1"'))
  assert.ok(resolved.includes('CRAFT_BIN= CRAFT_REPO= CRAFT_RELEASE_BASE= CRAFT_API_BASE= CRAFT_TARGET= sh "$CRAFT_FETCHER" --ensure --print-path'))
  assert.ok(resolved.includes('printf \'root=%s\\nbin=%s\\n\' "$CRAFT_ROOT_PATH" "$CRAFT_BIN_PATH"'))
  assert.ok(resolved.includes('cygpath -m "$CRAFT_ROOT_PATH"'))
  assert.ok(resolved.includes("two lines, root=<the plugin root> and bin=<the binary's path>,"))

  const located = locatePrompt({ craftBin: '/opt/craft', craftRoot: '', repo: '/work/repo' }, '0.40.1')
  assert.ok(located.includes('no usable integrations/shared/craft-cli.sh'))
  assert.ok(located.includes('printf \'root=%s\\n\' "$CRAFT_ROOT_PATH"'))
  assert.ok(located.includes('one line, root=<the plugin root>,'))

  const rooted = rootPrompt({ craftBin: '/opt/craft', craftRoot: '/p/craft', repo: '/work/repo' })
  assert.ok(rooted.includes('/p/craft'))
  assert.ok(rooted.includes('one line, root=<the plugin root>,'))
})

test('serviceOf and serveWith attach RUN_SCHEMA, pass sent on objects, and return limit when agent returns null after a limit', async () => {
  /** @type {Array<{ prompt: string, opts: Record<string, unknown> | undefined }>} */
  const calls = []
  /** @type {unknown[]} */
  const replies = [
    { exitCode: 0, stdout: 'ok', stderr: '' },
    { exitCode: 0, stdout: 'plain', stderr: '' },
    'non-object',
    'non-object-fallback',
    'You have hit your usage limit for today',
    null,
  ]
  const { limit, service } = serviceOf({
    agent: async (prompt, opts) => {
      calls.push({ prompt, opts })
      return replies.shift()
    },
    log: () => {},
  })
  const serve = serveWith(service, limit)

  const withSent = await serve('step:start', 'Start', 'run cmd', 'craft review start')
  assert.deepEqual(withSent, { exitCode: 0, stdout: 'ok', stderr: '', sent: 'craft review start' })
  assert.deepEqual(calls[0]?.opts, {
    label: 'step:start',
    phase: 'Start',
    schema: RUN_SCHEMA,
    model: 'haiku',
    effort: 'low',
    agentType: SERVICE_AGENT_TYPE,
  })

  const noSent = await serve('step:loc', 'Start', 'locate')
  assert.deepEqual(noSent, { exitCode: 0, stdout: 'plain', stderr: '' })

  const nonObj = await serve('step:raw', 'Start', 'raw', 'cmd')
  assert.equal(nonObj, 'non-object-fallback')

  const hit = await serve('step:hit', 'Submit', 'hit', 'cmd')
  assert.equal(limit.seen(), 'You have hit your usage limit for today')
  assert.deepEqual(hit, { limit: 'You have hit your usage limit for today' })

  const afterLimit = await serve('step:after', 'Submit', 'after', 'cmd')
  assert.deepEqual(afterLimit, { limit: 'You have hit your usage limit for today' })
})

test('serviceOf falls back to default agent type when missing, unless a usage limit has been seen', async () => {
  /** @type {Array<Record<string, unknown> | undefined>} */
  const seenOpts = []
  let call = 0
  const { limit, service } = serviceOf({
    agent: async (_prompt, opts) => {
      seenOpts.push(opts)
      call++
      if (call === 1) throw new Error(`Agent type '${SERVICE_AGENT_TYPE}' not found`)
      return { exitCode: 0, stdout: 'recovered', stderr: '' }
    },
    log: () => {},
  })

  const serve = serveWith(service, limit)
  const out = await serve('step:1', 'Start', 'p')
  assert.deepEqual(out, { exitCode: 0, stdout: 'recovered', stderr: '' })
  assert.equal(seenOpts.length, 2)
  assert.equal(seenOpts[0]?.['agentType'], SERVICE_AGENT_TYPE)
  assert.equal(seenOpts[1]?.['agentType'], undefined)

  /** @type {Array<Record<string, unknown> | undefined>} */
  const limitOpts = []
  let limitCall = 0
  const limited = serviceOf({
    agent: async (_prompt, opts) => {
      limitOpts.push(opts)
      limitCall++
      if (limitCall === 1) return 'You have hit your usage limit for today'
      throw new Error(`Agent type '${SERVICE_AGENT_TYPE}' not found`)
    },
    log: () => {},
  })
  const serveLimited = serveWith(limited.service, limited.limit)
  const hit = await serveLimited('step:limit', 'Submit', 'p')
  assert.deepEqual(hit, { limit: 'You have hit your usage limit for today' })
  assert.equal(limitOpts.length, 1, 'limit-triggered null does not rerun on default agent type')
  assert.deepEqual(limited.service.fallbacks(), [])

  await assert.rejects(() => serveLimited('step:after', 'Submit', 'p'), /not found/)
  assert.equal(limitOpts.length, 2, 'throw after a usage limit is not retried on default agent type')
  assert.deepEqual(limited.service.fallbacks(), [])
})
