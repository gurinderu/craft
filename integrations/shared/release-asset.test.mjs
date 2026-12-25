// Unit tests for release-asset.mjs: browser download first, transient REST API fallback, token scoping, and retry.
import assert from 'node:assert/strict'
import http from 'node:http'
import { afterEach, test } from 'vitest'

import { API_BASE, releaseAssets } from './release-asset.mjs'
import { HttpError } from './http-download.mjs'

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

/** Gate a local test server so unmatched paths (e.g. local port probers) get 404 without recording.
 * @param {RegExp} routes @param {http.RequestListener} handler @returns {http.RequestListener} */
const only = (routes, handler) => (req, res) => {
  if (routes.test(req.url ?? '')) {
    handler(req, res)
    return
  }
  res.writeHead(404)
  res.end()
}

/** @param {http.RequestListener} handler @returns {Promise<string>} */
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
      resolve(`http://127.0.0.1:${addr.port}`)
    })
  })
}

test('API_BASE points to api.github.com and browser 200 skips the API; non-transient 404 rejects directly', async () => {
  assert.equal(API_BASE, 'https://api.github.com')
  let apiCalls = 0
  const api = await startServer(
    only(/^\/repos\//, (_req, res) => {
      apiCalls++
      res.writeHead(200)
      res.end('{}')
    }),
  )
  const browser = await startServer((req, res) => {
    if (req.url === '/ok.tar.gz') {
      res.writeHead(200)
      res.end('direct-bytes')
      return
    }
    res.writeHead(404)
    res.end('missing')
  })

  const fetchAsset = releaseAssets({ base: browser, repo: 'o/r', version: '1.2.3', apiBase: api })
  assert.equal((await fetchAsset('ok.tar.gz')).toString('utf8'), 'direct-bytes')
  assert.equal(apiCalls, 0)

  await assert.rejects(
    () => fetchAsset('absent.tar.gz'),
    e => e instanceof HttpError && e.status === 404,
  )
  assert.equal(apiCalls, 0)
})

test('transient browser failure falls back to REST API, caches the release listing, and scopes token/version headers to apiBase', async () => {
  /** @type {http.IncomingHttpHeaders[]} */
  const externalHeaders = []
  const external = await startServer(
    only(/^\/assets\/2$/, (req, res) => {
      externalHeaders.push(req.headers)
      res.writeHead(200)
      res.end('external-asset')
    }),
  )

  let tagHits = 0
  /** @type {http.IncomingHttpHeaders[]} */
  const apiHeaders = []
  const api = await startServer(
    only(/^\/(?:repos\/o\/r\/releases\/tags\/v1\.0\.0|assets\/1)$/, (req, res) => {
      apiHeaders.push(req.headers)
      if (req.url === '/repos/o/r/releases/tags/v1.0.0') {
        tagHits++
        res.writeHead(200, { 'content-type': 'application/json' })
        res.end(
          JSON.stringify({
            assets: [null, { name: 123, url: 'bad' }, { name: 'a.bin', url: `${api}/assets/1` }, { name: 'b.bin', url: `${external}/assets/2` }],
          }),
        )
        return
      }
      res.writeHead(200)
      res.end('api-asset')
    }),
  )

  const browser = await startServer(
    only(/^\/(?:a|b|missing)\.bin$/, (_req, res) => {
      res.writeHead(504)
      res.end('gateway timeout')
    }),
  )

  const fetchAsset = releaseAssets({ base: browser, repo: 'o/r', version: '1.0.0', apiBase: api, token: 'tok-123' })
  assert.equal((await fetchAsset('a.bin')).toString('utf8'), 'api-asset')
  assert.equal((await fetchAsset('b.bin')).toString('utf8'), 'external-asset')
  assert.equal(tagHits, 1, 'release listing is fetched once across assets')

  const firstApi = apiHeaders[0]
  const secondApi = apiHeaders[1]
  const firstExt = externalHeaders[0]
  assert.ok(firstApi)
  assert.ok(secondApi)
  assert.ok(firstExt)

  assert.equal(firstApi.accept, 'application/vnd.github+json')
  assert.equal(firstApi['user-agent'], 'craft-bin')
  assert.equal(firstApi['x-github-api-version'], '2022-11-28')
  assert.equal(firstApi.authorization, 'Bearer tok-123')

  assert.equal(secondApi.accept, 'application/octet-stream')
  assert.equal(secondApi.authorization, 'Bearer tok-123')

  assert.equal(firstExt.accept, 'application/octet-stream')
  assert.equal(firstExt['user-agent'], 'craft-bin')
  assert.equal(firstExt.authorization, undefined, 'token never goes to a non-API origin')
  assert.equal(firstExt['x-github-api-version'], undefined, 'API version never goes to a non-API origin')

  await assert.rejects(() => fetchAsset('missing.bin'), /HTTP 504[\s\S]*then through the API: release v1\.0\.0 of o\/r has no asset missing\.bin/)
})

test('retries anonymously once when the token is refused (401/403) and surfaces both errors if both fail', async () => {
  const browser = await startServer(
    only(/^\/x\.bin$/, (_req, res) => {
      res.writeHead(429)
      res.end('rate limited')
    }),
  )

  let mode = 'retry-ok'
  /** @type {Array<string | undefined>} */
  const authSeen = []
  const api = await startServer(
    only(/^\/(?:repos\/o\/r\/releases\/tags\/v2\.0\.0|dl\/x)$/, (req, res) => {
      authSeen.push(req.headers.authorization)
      if (mode === 'retry-ok') {
        if (req.headers.authorization) {
          res.writeHead(401)
          res.end('bad token')
          return
        }
        if (req.url?.includes('/releases/tags/')) {
          res.writeHead(200)
          res.end(JSON.stringify({ assets: [{ name: 'x.bin', url: `${api}/dl/x` }] }))
          return
        }
        res.writeHead(200)
        res.end('anon-ok')
        return
      }
      if (mode === 'retry-fail') {
        res.writeHead(req.headers.authorization ? 403 : 500)
        res.end('fail')
        return
      }
      if (mode === 'non-refusal') {
        res.writeHead(502)
        res.end('bad gateway')
        return
      }
      res.writeHead(200)
      res.end(JSON.stringify({ assets: 'not-an-array' }))
    }),
  )

  const okFetch = releaseAssets({ base: browser, repo: 'o/r', version: '2.0.0', apiBase: api, token: 'expired' })
  assert.equal((await okFetch('x.bin')).toString('utf8'), 'anon-ok')
  assert.deepEqual(authSeen.slice(0, 2), ['Bearer expired', undefined])

  mode = 'retry-fail'
  const failFetch = releaseAssets({ base: browser, repo: 'o/r', version: '2.0.0', apiBase: api, token: 'bad' })
  await assert.rejects(() => failFetch('x.bin'), /HTTP 429[\s\S]*then through the API: with the token: HTTP 403[\s\S]*without it: HTTP 500/)

  mode = 'non-refusal'
  const before = authSeen.length
  const errFetch = releaseAssets({ base: browser, repo: 'o/r', version: '2.0.0', apiBase: api, token: 'ok' })
  await assert.rejects(() => errFetch('x.bin'), /HTTP 429[\s\S]*then through the API: HTTP 502/)
  assert.equal(authSeen.length - before, 1, 'non-401/403 API error is not retried anonymously')

  mode = 'bad-assets'
  const badAssets = releaseAssets({ base: browser, repo: 'o/r', version: '2.0.0', apiBase: api })
  await assert.rejects(() => badAssets('x.bin'), /has no asset x\.bin/)
})
