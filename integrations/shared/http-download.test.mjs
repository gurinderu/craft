// Unit tests for http-download.mjs: HTTP(S) GET body fetching, redirects, header stripping, errors, and transience.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import http from 'node:http'
import https from 'node:https'
import os from 'node:os'
import path from 'node:path'
import { afterEach, test } from 'vitest'

import { HttpError, download, isTransient } from './http-download.mjs'

/** @type {Array<http.Server | https.Server>} */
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

/** Gate a local test server so unmatched paths (e.g. local port probers) get 404 without recording or redirecting.
 * @param {RegExp} routes @param {http.RequestListener} handler @returns {http.RequestListener} */
const only = (routes, handler) => (req, res) => {
  if (routes.test(req.url ?? '')) {
    handler(req, res)
    return
  }
  res.writeHead(404)
  res.end()
}

/** @param {http.Server | https.Server} server @param {'http' | 'https'} scheme @returns {Promise<string>} */
function listen(server, scheme) {
  return new Promise((resolve, reject) => {
    servers.push(server)
    server.once('error', reject)
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address()
      if (!addr || typeof addr === 'string') {
        reject(new Error('unexpected server address'))
        return
      }
      resolve(`${scheme}://127.0.0.1:${addr.port}`)
    })
  })
}

/** @param {http.RequestListener} handler @returns {Promise<string>} */
const startServer = handler => listen(http.createServer(handler), 'http')

/** @param {{ key: Buffer, cert: Buffer }} tls @param {http.RequestListener} handler @returns {Promise<string>} */
const startHttpsServer = (tls, handler) => listen(https.createServer(tls, handler), 'https')

/** Ephemeral self-signed EC cert for 127.0.0.1 (no static key committed). @returns {{ key: Buffer, cert: Buffer }} */
function generateLoopbackCert() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-tls-'))
  try {
    const keyPath = path.join(dir, 'key.pem')
    const certPath = path.join(dir, 'cert.pem')
    execFileSync(
      'openssl',
      [
        'req',
        '-x509',
        '-newkey',
        'ec',
        '-pkeyopt',
        'ec_paramgen_curve:prime256v1',
        '-nodes',
        '-keyout',
        keyPath,
        '-out',
        certPath,
        '-days',
        '1',
        '-subj',
        '/CN=127.0.0.1',
        '-addext',
        'subjectAltName=IP:127.0.0.1',
      ],
      { stdio: 'ignore' },
    )
    return { key: fs.readFileSync(keyPath), cert: fs.readFileSync(certPath) }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
}

/** Trust `cert` on `https.globalAgent` for one test, then restore it and drop cached TLS sockets.
 * @template T @param {Buffer} cert @param {() => Promise<T>} fn @returns {Promise<T>} */
async function withTrustedCa(cert, fn) {
  const prevCa = https.globalAgent.options.ca
  https.globalAgent.options.ca = cert
  try {
    return await fn()
  } finally {
    if (prevCa === undefined) delete https.globalAgent.options.ca
    else https.globalAgent.options.ca = prevCa
    https.globalAgent.destroy()
  }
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

  const body = await download(`${srv}/ok`)
  assert.equal(body.toString('utf8'), 'hello world')

  await assert.rejects(
    () => download(`${srv}/missing`),
    e => e instanceof HttpError && e.status === 404,
  )
  await assert.rejects(
    () => download(`${srv}/no-loc`),
    e => e instanceof HttpError && e.status === 302,
  )
})

test('download keeps origin-only headers on same-origin redirects and strips them across origins', async () => {
  /** @type {http.IncomingHttpHeaders[]} */
  const seenTarget = []
  const target = await startServer(
    only(/^\/file$/, (req, res) => {
      seenTarget.push(req.headers)
      res.writeHead(200)
      res.end('cross-origin-body')
    }),
  )

  /** @type {http.IncomingHttpHeaders[]} */
  const seenSame = []
  const origin = await startServer(
    only(/^\/(?:same|final|cross)$/, (req, res) => {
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
      res.writeHead(307, { location: `${target}/file` })
      res.end()
    }),
  )

  const headers = {
    Authorization: 'Bearer secret',
    'X-GitHub-Api-Version': '2022-11-28',
    'user-agent': 'craft-test',
  }

  const sameBody = await download(`${origin}/same`, { headers })
  assert.equal(sameBody.toString('utf8'), 'same-origin-body')
  const sameReq = seenSame[0]
  assert.ok(sameReq)
  assert.equal(sameReq.authorization, 'Bearer secret')
  assert.equal(sameReq['x-github-api-version'], '2022-11-28')
  assert.equal(sameReq['user-agent'], 'craft-test')

  const crossBody = await download(`${origin}/cross`, { headers })
  assert.equal(crossBody.toString('utf8'), 'cross-origin-body')
  const targetReq = seenTarget[0]
  assert.ok(targetReq)
  assert.equal(targetReq.authorization, undefined)
  assert.equal(targetReq['x-github-api-version'], undefined)
  assert.equal(targetReq['user-agent'], 'craft-test')
})

test('download enforces the 5-redirect ceiling and propagates connection errors', async () => {
  const srv = await startServer(
    only(/^\/\d+$/, (req, res) => {
      const n = Number((req.url ?? '/0').slice(1))
      if (n > 0) {
        res.writeHead(302, { location: `/${n - 1}` })
        res.end()
        return
      }
      res.writeHead(200)
      res.end('done')
    }),
  )

  assert.equal((await download(`${srv}/5`)).toString('utf8'), 'done')
  await assert.rejects(() => download(`${srv}/6`), /more than 5 redirects from/)
  await assert.rejects(() => download(`${srv}/1`, { hops: 5 }), /more than 5 redirects from/)

  const closed = http.createServer()
  await new Promise(resolve => closed.listen(0, '127.0.0.1', () => resolve(undefined)))
  const addr = closed.address()
  assert.ok(addr && typeof addr === 'object')
  await new Promise(resolve => closed.close(() => resolve(undefined)))
  await assert.rejects(
    () => download(`http://127.0.0.1:${addr.port}/unreachable`),
    e => e instanceof Error && typeof (/** @type {{ code?: unknown }} */ (e).code) === 'string',
  )
})

test('download fetches over https, follows https redirects, and refuses https-to-http downgrades', async () => {
  const tls = generateLoopbackCert()
  let plainHits = 0
  const plain = await startServer(
    only(/^\/secret$/, (_req, res) => {
      plainHits++
      res.writeHead(200)
      res.end('leaked')
    }),
  )
  const secure = await startHttpsServer(
    tls,
    only(/^\/(?:ok|redirect|downgrade)$/, (req, res) => {
      if (req.url === '/ok') {
        res.writeHead(200)
        res.end('tls-ok')
        return
      }
      if (req.url === '/redirect') {
        res.writeHead(302, { location: '/ok' })
        res.end()
        return
      }
      res.writeHead(302, { location: `${plain}/secret` })
      res.end()
    }),
  )

  await withTrustedCa(tls.cert, async () => {
    assert.equal((await download(`${secure}/ok`)).toString('utf8'), 'tls-ok')
    assert.equal((await download(`${secure}/redirect`)).toString('utf8'), 'tls-ok')
    await assert.rejects(() => download(`${secure}/downgrade`), /refused a redirect from https to http: at/)
    assert.equal(plainHits, 0, 'refused downgrade never contacts the plain http target')
  })

  await assert.rejects(
    () => download(`${secure}/ok`),
    e => e instanceof Error && typeof (/** @type {{ code?: unknown }} */ (e).code) === 'string',
  )
})
