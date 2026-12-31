import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { toolEnv } from './childProcess.ts'
import { createReadStream } from 'node:fs'
import { copyFile, mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { extname, join, resolve, sep } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium } from '@playwright/test'
import { build } from 'vite'
import type { SearchInput, SearchResult } from '../src/reader/searchTypes.ts'

const web = fileURLToPath(new URL('..', import.meta.url))
const book = '00000000-0000-0000-0000-000000000001'
const otherBook = '00000000-0000-0000-0000-000000000002'
const workshop = '00000000-0000-0000-0000-000000000003'
const documents = [
  {
    entry: { key: book, kind: 'book', id: 'travel', title: '旅の記録', parent: null, workshop, scope: null },
    fragments: [{ field: 'title', anchor: null, text: '旅の記録' }],
    snippet: '記録',
    links: [], tags: [],
  },
  {
    entry: { key: '00000000-0000-0000-0000-000000000004', kind: 'page', id: null, title: '桃', parent: book, workshop, scope: null },
    fragments: [{ field: 'body', anchor: 'entry', text: '🍑 すももは走った。\n交換札 pickup' }],
    snippet: '桃の話',
    links: [], tags: [],
  },
]
const methods: [string, number][] = [['bm25', 1.5], ['exact', 3]]
const requests: SearchInput[] = [
  { book, workshop, condition: { and: [{ term: '交換札' }, { not: { term: '廃止' } }] }, fields: ['body'], methods: Object.fromEntries(methods), explain: true,
    context: {anchor_page: book, active_documents: [book], weights: {child: 7}} },
  { book, query: '走る', preprocess: 'lindera', methods: { exact: 2 }, explain: true },
]
const dictDir = process.env.SOUSARC_TEST_IPADIC
const fingerprint = 'ab'.repeat(32)
const csp = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"

async function nativeResults(dir: string, inputs: SearchInput[]): Promise<SearchResult[]> {
  const manifest = join(dir, 'Cargo.toml')
  const source = join(web, 'tests/book-search-native.rs')
  const search = resolve(web, '../crates/search')
  const lindera = resolve(web, '../crates/lindera')
  await writeFile(manifest, `
[package]
name = "sousarc-book-search-parity"
version = "0.0.0"
edition = "2024"

[[bin]]
name = "sousarc-book-search-parity"
path = ${JSON.stringify(source)}

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sousarc-search = { path = ${JSON.stringify(search)} }
${dictDir ? `sousarc-lindera = { path = ${JSON.stringify(lindera)} }\n[features]\ndictionary = []\n` : ''}
`)
  await copyFile(resolve(web, '../Cargo.lock'), join(dir, 'Cargo.lock'))
  const native = spawnSync('cargo', [
    'run', '--quiet', '--manifest-path', manifest, ...(dictDir ? ['--features', 'dictionary'] : []),
  ], {
    encoding: 'utf8',
    input: JSON.stringify({ requests: inputs, documents }),
    env: {
      ...toolEnv(),
      CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR ?? resolve(web, '../target'),
      ...(dictDir ? { SOUSARC_TEST_IPADIC: dictDir } : {}),
    },
  })
  assert.equal(native.error === undefined, true)
  assert.equal(native.status, 0)
  try {
    return JSON.parse(native.stdout)
  } catch {
    throw new Error('test.search.invalid_result')
  }
}

test('production module Worker matches native search and discards invalid local results', async t => {
  const scratch = await mkdtemp(join(tmpdir(), 'sousarc-book-search-test-'))
  t.after(() => rm(scratch, { recursive: true, force: true }))
  const [plain, lindera] = await nativeResults(scratch, dictDir ? requests : requests.slice(0, 1))
  assert.equal(plain.hits[0]?.anchor, 'entry')
  if (dictDir) assert.equal(lindera.hits[0]?.anchor, 'entry')
  const outDir = join(scratch, 'dist')
  await build({
    root: web,
    configFile: join(web, 'bookSearch.vite.config.ts'),
    logLevel: 'silent',
    build: { outDir, emptyOutDir: true, rollupOptions: { input: join(web, 'tests/book-search-page.html') } },
  })

  let revision = 'view-1'
  let changeAfterSearch = false
  let snapshotError = 0
  let snapshotTooLarge = false
  let revisionError = 0
  let dictionaryError = 0
  let dictionaryName = 'ipadic'
  const serverQueries: SearchInput[] = []
  const requestsSeen: { path: string; csrf?: string | string[]; cookie?: string }[] = []
  const server = createServer(async (request, response) => {
    const path = new URL(request.url ?? '/', 'http://localhost').pathname
    requestsSeen.push({ path, csrf: request.headers['x-sousarc-csrf'], cookie: request.headers.cookie })
    response.setHeader('Content-Security-Policy', csp)
    response.setHeader('X-Content-Type-Options', 'nosniff')
    const reject = (status: number) => response.writeHead(status).end()
    const json = (data: unknown) => response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify(data))
    if (path === '/api/v1/search' && request.method === 'QUERY') {
      let body = ''
      for await (const chunk of request) body += chunk
      serverQueries.push(JSON.parse(body))
      return json({ hits: [], incomplete: true })
    }
    if (path === '/api/v1/search/capabilities') {
      if (changeAfterSearch) {
        revision = 'view-2'
        changeAfterSearch = false
      }
      return json({ methods: ['exact', 'bm25'], preprocess: ['whitespace', 'lindera'], dictionary: { name: dictionaryName, fingerprint } })
    }
    if (path.endsWith('/revision')) return revisionError ? reject(revisionError) : json({ revision })
    if (path.endsWith('/snapshot')) {
      if (snapshotError) return reject(snapshotError)
      if (snapshotTooLarge) {
        return response.writeHead(200, { 'Content-Type': 'application/json' }).end(' '.repeat(8 * 1024 * 1024 + 1))
      }
      return json({ revision, documents })
    }
    if (path.startsWith('/api/v1/search/dictionary/')) {
      if (dictionaryError) return reject(dictionaryError)
      if (!dictDir || !path.startsWith(`/api/v1/search/dictionary/${fingerprint}/`)) return reject(404)
      const file = resolve(dictDir, path.split('/').at(-1) ?? '')
      if (!file.startsWith(resolve(dictDir) + sep)) return reject(404)
      try {
        response.setHeader('Content-Type', 'application/octet-stream')
        response.setHeader('Content-Length', (await stat(file)).size)
        const stream = createReadStream(file)
        stream.on('error', () => response.destroy())
        response.on('close', () => stream.destroy())
        return stream.pipe(response)
      } catch {
        return reject(404)
      }
    }
    const file = resolve(outDir, '.' + path)
    if (!file.startsWith(outDir + sep)) return reject(404)
    const mime: Record<string, string> = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' }
    try {
      response.writeHead(200, { 'Content-Type': mime[extname(file)] }).end(await readFile(file))
    } catch {
      response.destroy()
    }
    return undefined
  })
  await new Promise<void>(resolve => { server.listen(0, '127.0.0.1', resolve) })
  t.after(() => { server.closeAllConnections(); server.close() })
  const address = server.address()
  assert.ok(address && typeof address === 'object')
  const browser = await chromium.launch()
  t.after(() => browser.close())
  const page = await browser.newPage()
  const origin = `http://127.0.0.1:${address.port}`
  await page.context().addCookies([{ name: 'session', value: 'test', url: origin }])
  await page.goto(origin + '/tests/book-search-page.html')
  await page.waitForFunction(() => 'searchBook' in window)
  const search = (input: SearchInput, weights?: [string, number][]) =>
    page.evaluate(([request, methods]) => window.searchBook(request, methods), [input, weights] as const)

  const snapshots = () => requestsSeen.filter(request => request.path.endsWith('/snapshot')).length
  const dictionaryDownloads = () => requestsSeen.filter(request => request.path.includes('/dictionary/')).length
  const fallback = { hits: [], incomplete: true }
  assert.deepEqual(await search(requests[0], methods), plain)
  assert.deepEqual(await search(requests[0]), plain)
  assert.equal(snapshots(), 1)
  assert.equal(serverQueries.length, 0)
  assert.equal(dictionaryDownloads(), 0)
  assert.equal(requestsSeen.some(({ path }) => path.includes('lindera') || path.includes('bookSearchDictionary')), false)

  if (dictDir) {
    assert.deepEqual(await search({ ...requests[1], workshop }), lindera)
    assert.deepEqual(await search({ ...requests[1], workshop }), lindera)
    assert.equal(dictionaryDownloads(), 9)
    assert.ok(requestsSeen.some(({ path }) => path.includes('lindera_wasm_bg') && path.endsWith('.wasm')))
  }

  changeAfterSearch = true
  assert.deepEqual(await search(requests[0], methods), fallback)
  assert.deepEqual(serverQueries.at(-1), requests[0])
  const afterStale = snapshots()
  assert.deepEqual(await search(requests[0]), plain)
  assert.equal(snapshots(), afterStale + 1)

  // Another Book gets an independent snapshot even if the opaque revision repeats.
  assert.deepEqual(await search({ ...requests[0], book: otherBook }), plain)
  assert.equal(snapshots(), afterStale + 2)
  snapshotError = 413
  assert.deepEqual(await search(requests[0]), fallback)
  assert.deepEqual(serverQueries.at(-1), requests[0])
  snapshotError = 0
  snapshotTooLarge = true
  assert.deepEqual(await search(requests[0]), fallback)
  assert.deepEqual(serverQueries.at(-1), requests[0])
  snapshotTooLarge = false

  const beforeUnsupported = dictionaryDownloads()
  dictionaryName = 'ipadic-neologd'
  assert.deepEqual(await search(requests[1]), fallback)
  assert.deepEqual(serverQueries.at(-1), requests[1])
  assert.equal(dictionaryDownloads(), beforeUnsupported)

  dictionaryName = 'ipadic'
  dictionaryError = 404
  assert.deepEqual(await search(requests[1]), fallback)
  assert.deepEqual(serverQueries.at(-1), requests[1])

  dictionaryError = 401
  const beforeUnauthorized = serverQueries.length
  await page.evaluate(() => {
    window.addEventListener('sousarc-session-expired', () => Object.assign(window, { searchExpired: true }), { once: true })
  })
  assert.deepEqual(await search(requests[1]), { name: 'Error', status: 401 })
  assert.equal(await page.evaluate(() => 'searchExpired' in window), true)
  assert.deepEqual(await search(requests[1]), { name: 'AbortError', status: undefined })
  assert.equal(serverQueries.length, beforeUnauthorized)
  await page.evaluate(() => window.resetBookSearch())
  revisionError = 404
  assert.deepEqual(await search(requests[0]), { name: 'Error', status: 404 })
  assert.equal(serverQueries.length, beforeUnauthorized)

  for (const { path, csrf, cookie } of requestsSeen.filter(request => request.path.startsWith('/api/'))) {
    assert.equal(csrf, '1', path)
    assert.equal(cookie, 'session=test', path)
  }
})
