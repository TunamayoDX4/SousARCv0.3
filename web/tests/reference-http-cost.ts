// Standalone measurement with a disposable server pair. See doc/implement/reference-cost.md.
import { chromium, request, type APIResponse } from '@playwright/test'
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'
import type { EditableBody } from '../src/reader/types.ts'
import type { Reference } from '../src/references/types.ts'
import { book, money, owner, register } from './e2e/editor-library.ts'
import { startHarness } from './e2e/harness.ts'
import { replaceBody } from './e2e/reference-library.ts'

const fixture: EditableBody = JSON.parse(readFileSync(
  new URL('../../crates/ssdf/tests/fixtures/reference-cost.json', import.meta.url), 'utf8'))
const path = '/api/v1/external'
const backend = process.argv[2] ?? 'fjall'
if (backend !== 'fjall' && backend !== 'postgresql') throw new Error('Expected fjall or postgresql')

function destination(keys: string[], copies: number): EditableBody {
  const children: EditableBody['doc-root']['children'] = []
  for (let i = 0; i < copies; i++) {
    for (const document of keys) {
      const refs: Reference[] = [
        { kind: 'import', document, export_id: fixture.metadata!.exports![0].id },
        { kind: 'retrieve', document, target: { kind: 'table', key: 'total00000A' } },
        { kind: 'index', document }, { kind: 'snippet', document, mode: 'headings' },
      ]
      for (const ref of refs) children.push({
        type: 'block_reference', key: 'Q' + String(children.length + 1).padStart(9, '0') + 'A', ref,
      })
    }
  }
  return { schema_version: 11, 'doc-root': { type: 'section', anchor: 'Q000000000A',
    heading: { level: 1, title: '第一章' }, children } }
}

async function checked(response: APIResponse, status = 200) {
  assert.equal(response.status(), status, new URL(response.url()).pathname + ' returned ' + response.status())
  return response
}

async function median(run: () => Promise<APIResponse>, validate?: (body: Buffer) => void) {
  const timings = []
  let size = 0
  for (let n = 0; n < 13; n++) {
    const start = performance.now()
    const response = await run()
    const body = await response.body()
    const elapsed = performance.now() - start
    await checked(response)
    validate?.(body)
    size = body.byteLength
    await response.dispose()
    if (n >= 2) timings.push(elapsed)
  }
  return [Number(timings.sort((a, b) => a - b)[5].toFixed(2)), size]
}

async function measure(harness: Awaited<ReturnType<typeof startHarness>>) {
  const browser = await chromium.launch()
  const client = await request.newContext({ baseURL: harness.url, ignoreHTTPSErrors: true })
  try {
    const page = await browser.newPage({ ignoreHTTPSErrors: true })
    await register(page, harness.url, owner)
    await harness.seed(owner)
    await page.reload()
    const csrf = { Origin: harness.url, 'X-SousARC-CSRF': '1' }
    const issued = await checked(await page.request.post(harness.url + '/api/v1/auth/api-tokens', {
      headers: csrf, data: { name: 'references', target: { kind: 'book', key: book.key }, read: true, write: true },
    }), 201)
    const headers = { Authorization: 'Bearer ' + (await issued.json()).token }
    const handle = async (key: string) => {
      const response = await checked(await client.post(path + '/handles', { headers, data: { key } }))
      return (await response.json()).handle
    }
    const parent = await handle(book.key)
    const url = path + '/documents/' + await handle(money.key) + '/export'
    // Keep the whole Book, including all search candidates, fixed in every case.
    const all = []
    for (let i = 0; i < 32; i++) {
      const created = await checked(await client.post(path + '/pages', { headers, data: {
        parent_handle: parent, request_id: randomUUID(), title: '設定資料', body: fixture,
      } }))
      all.push((await created.json()).entry.key as string)
    }
    const sources = (data: object) => page.request.fetch(harness.url + '/api/v1/reference-sources', {
      method: 'QUERY', headers: csrf, data,
    })
    const search = (resolution: string) => client.fetch(path + '/search', { method: 'QUERY', headers, data: {
      resolution, query: '隊長は青葉', methods: { exact: 1 }, fields: ['body'], preprocess: 'identity', book: book.key, limit: 100,
    } })
    for (const [count, copies] of [[0, 1], [1, 1], [10, 1], [32, 1], [1, 32]]) {
      const keys = all.slice(0, count)
      await replaceBody(page, money.key, destination(keys, copies))
      const check: Record<string, string> = {}
      const screen = await median(() => page.request.get(harness.url + '/api/v1/documents/' + money.key))
      const batch = count ? await median(() => sources({ keys }), bytes => {
        const rows = JSON.parse(bytes.toString()).sources
        assert.equal(rows.length, count)
        for (const row of rows) check[row.key] = row.version
        assert.equal(Object.keys(check).length, count)
      }) : null
      const verify = count ? await median(() => sources({ keys: [], check })) : null
      const markdown = (resolution: string, expected: number) => median(
        () => client.get(url, { headers, params: { format: 'markdown', resolution } }), bytes => {
          const body = bytes.toString()
          assert.equal(body.split('隊長は青葉').length - 1, expected)
          assert.equal(body.split('>49<').length - 1, expected)
        })
      const find = (resolution: string) => median(() => search(resolution), bytes => {
        const { hits, incomplete } = JSON.parse(bytes.toString())
        assert.equal(incomplete, false)
        assert.equal(hits.length, 32 + Number(resolution === 'resolved' && count > 0))
      })
      const original = await markdown('source', 0)
      const expanded = await markdown('resolved', count * copies)
      const plainSearch = await find('source')
      const expandedSearch = await find('resolved')
      console.log(JSON.stringify({ backend, count, copies, screen, batch, verify, original, expanded, plainSearch, expandedSearch }))
    }
  } finally {
    await client.dispose()
    await browser.close()
  }
}

const server = await startHarness(backend, { emailDelivery: false })
try {
  await measure(server)
} finally {
  await server.close()
}
