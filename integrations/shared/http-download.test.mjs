// Unit tests for http-download.mjs: HTTP(S) GET body fetching, redirects, header stripping, errors, and transience.
import assert from 'node:assert/strict'
import http from 'node:http'
import { afterEach, test } from 'vitest'

import { HttpError, download, isTransient } from './http-download.mjs'

/** @type {http.Server[]} */
const servers = []

afterEach(async () => {
  await Promise.all(
    servers.splice(0).map(
      s =>
        new Promise(resolve => {
          s.close(() => resolve(undefined))
        }),
    ),
  )
})

/** @param {http.RequestListener} handler @returns {Promise<{ url: string, port: number }>} */
function startServer(handler) {
  return new Promise((resolve, reject) => {
    const server = http.createServer(handler)
    servers.push(server)
    server.once('error', reject)
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address()
      if (!addr || typeof addr === 'string') {
        reject(new Error('unexpected server address'))
        return
      }
      resolve({ url: `http://127.0.0.1:${addr.port}`, port: addr.port })
    })
  })
}

test('HttpError formats status and url, and isTransient classifies 5xx, 429, and Node error codes', () => {
  const err500 = new HttpError(500, 'https://example.test/a')
  assert.equal(err500.status, 500)
  assert.equal(err500.message, 'HTTP 500 for https://example.test/a')

  assert.equal(isTransient(err500), true)
  assert.equal(isTransient(new HttpError(504, 'u')), true)
  assert.equal(isTransient(new HttpError(429, 'u')), true)
  assert.equal(isTransient(new HttpError(499, 'u')), false)
  assert.equal(isTransient(new HttpError(404, 'u')), false)
  assert.equal(isTransient(new HttpError(401, 'u')), false)
  assert.equal(isTransient(Object.assign(new Error('reset'), { code: 'ECONNRESET' })), true)
  assert.equal(isTransient(Object.assign(new Error('bad code'), { code: 123 })), false)
  assert.equal(isTransient(new Error('plain')), false)
  assert.equal(isTransient({ code: 'ETIMEDOUT' }), false)
  assert.equal(isTransient('ETIMEDOUT'), false)
})

test('download rejects non-http(s) URLs and non-200 responses, and concatenates streamed chunks', async () => {
  await assert.rejects(() => download('ftp://example.test/file'), /not an http\(s\) URL: ftp:\/\/example\.test\/file/)
  await assert.rejects(() => download('file:///etc/hosts'), /not an http\(s\) URL/)

  const srv = await startServer((req, res) => {
    if (req.url === '/ok') {
      res.writeHead(200)
      res.write('hello ')
      res.end('world')
      return
    }
    if (req.url === '/no-loc') {
      res.writeHead(302)
      res.end()
      return
    }
    res.writeHead(404)
    res.end('missing')
  })

  const body = await download(`${srv.url}/ok`)
  assert.equal(body.toString('utf8'), 'hello world')

  await assert.rejects(
    () => download(`${srv.url}/missing`),
    e => e instanceof HttpError && e.status === 404,
  )
  await assert.rejects(
    () => download(`${srv.url}/no-loc`),
    e => e instanceof HttpError && e.status === 302,
  )
})

test('download keeps origin-only headers on same-origin redirects and strips them across origins', async () => {
  /** @type {http.IncomingHttpHeaders[]} */
  const seenTarget = []
  const target = await startServer((req, res) => {
    seenTarget.push(req.headers)
    res.writeHead(200)
    res.end('cross-origin-body')
  })

  /** @type {http.IncomingHttpHeaders[]} */
  const seenSame = []
  const origin = await startServer((req, res) => {
    if (req.url === '/same') {
      res.writeHead(302, { location: '/final' })
      res.end()
      return
    }
    if (req.url === '/final') {
      seenSame.push(req.headers)
      res.writeHead(200)
      res.end('same-origin-body')
      return
    }
    res.writeHead(307, { location: `${target.url}/file` })
    res.end()
  })

  const headers = {
    Authorization: 'Bearer secret',
    'X-GitHub-Api-Version': '2022-11-28',
    'user-agent': 'craft-test',
  }

  const sameBody = await download(`${origin.url}/same`, { headers })
  assert.equal(sameBody.toString('utf8'), 'same-origin-body')
  const sameReq = seenSame[0]
  assert.ok(sameReq)
  assert.equal(sameReq.authorization, 'Bearer secret')
  assert.equal(sameReq['x-github-api-version'], '2022-11-28')
  assert.equal(sameReq['user-agent'], 'craft-test')

  const crossBody = await download(`${origin.url}/cross`, { headers })
  assert.equal(crossBody.toString('utf8'), 'cross-origin-body')
  const targetReq = seenTarget[0]
  assert.ok(targetReq)
  assert.equal(targetReq.authorization, undefined)
  assert.equal(targetReq['x-github-api-version'], undefined)
  assert.equal(targetReq['user-agent'], 'craft-test')
})

test('download enforces the 5-redirect ceiling and propagates connection errors', async () => {
  const srv = await startServer((req, res) => {
    const n = Number((req.url ?? '/0').slice(1))
    if (n > 0) {
      res.writeHead(302, { location: `/${n - 1}` })
      res.end()
      return
    }
    res.writeHead(200)
    res.end('done')
  })

  assert.equal((await download(`${srv.url}/5`)).toString('utf8'), 'done')
  await assert.rejects(() => download(`${srv.url}/6`), /more than 5 redirects from/)
  await assert.rejects(() => download(`${srv.url}/1`, { hops: 5 }), /more than 5 redirects from/)

  await assert.rejects(
    () => download('http://127.0.0.1:1/unreachable'),
    e => e instanceof Error && typeof (/** @type {{ code?: unknown }} */ (e).code) === 'string',
  )
})
