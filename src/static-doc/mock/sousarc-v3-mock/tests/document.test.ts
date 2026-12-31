import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { loadDocument, parseDocument } from '../src/app/documents/document.ts'
import { createDocumentIndex, documentKey } from '../src/app/documents/targets.ts'
import type { BookDocument } from '../src/app/documents/types.ts'

const assets = new URL('../src/assets/workshops/sousarc/', import.meta.url)
const book: BookDocument = JSON.parse(await readFile(new URL('books/sprite-ideas.json', assets), 'utf8'))
const fixture = JSON.parse(await readFile(new URL('documents/sprite-settings.json', assets), 'utf8'))
const path = 'documents/sprite-settings.json'
const urls = { [path]: '/mock/body.json' }

test('all seven book/page references resolve to independent valid documents', async () => {
  const { targets } = createDocumentIndex([book])
  assert.equal(targets.length, 7)
  assert.equal(new Set(targets.map((target) => target.bodyPath)).size, 7)
  for (const row of targets) {
    assert.ok(row.bodyPath)
    const value = JSON.parse(await readFile(new URL(row.bodyPath, assets), 'utf8'))
    const body = parseDocument(value)
    assert.equal(body['doc-root'].heading.level, 1)
    assert.equal(body['doc-root'].heading.title, row.key === documentKey('book', book.book_uuid) ? 'スプライトの設定' : row.title)
    assert.ok(body['doc-root'].children.length > 0)
  }
})

test('admission preserves repeated paragraph order, section nesting, lists, tables and inline marks', () => {
  assert.deepEqual(parseDocument(fixture), fixture)
  const root = parseDocument(fixture)['doc-root']
  assert.deepEqual(root.children.map((node) => node.type), ['paragraph', 'paragraph', 'section', 'section', 'section'])
  assert.equal(root.children[0].type, 'paragraph')
  const source = JSON.stringify(fixture)
  for (const type of ['strong', 'emphasis', 'code', 'list_item', 'table_row', 'table_cell', 'quote']) {
    assert.ok(source.includes(`"type":"${type}"`), type)
  }
})

test('plain text is preserved, including punctuation that resembles markup', () => {
  const body = structuredClone(fixture)
  body['doc-root'].children = [{ type: 'paragraph', children: [{ type: 'text', text: '<script>hello</script> **literal**' }] }]
  assert.deepEqual(parseDocument(body), body)
})

test('unsupported schema and invalid root/heading levels identify their source', () => {
  assert.throws(() => parseDocument({ ...fixture, schema_version: 2 }), /document.schema_version/)
  const body = structuredClone(fixture)
  body['doc-root'].heading.level = 7
  assert.throws(() => parseDocument(body), /heading.level.*1〜6/)
  body['doc-root'].heading.level = 2
  assert.throws(() => parseDocument(body), /doc-root.heading.level.*1が必要/)
  body['doc-root'].type = 'paragraph'
  assert.throws(() => parseDocument(body), /doc-root.type.*対応していません/)
})

test('unsupported nested nodes and wrong child categories are rejected rather than omitted', () => {
  const body = structuredClone(fixture)
  body['doc-root'].children = [{ type: 'section', heading: { level: 2, title: '節' }, children: [{ type: 'image' }] }]
  assert.throws(() => parseDocument(body), /children\[0\].children\[0\].type.*対応していません/)
  body['doc-root'].children = [{ type: 'paragraph', children: [{ type: 'section' }] }]
  assert.throws(() => parseDocument(body), /children\[0\].children\[0\].type.*対応していません/)
})

test('invalid list, table and inline payloads report the precise field', () => {
  const body = structuredClone(fixture)
  body['doc-root'].children = [{ type: 'list', ordered: 'yes', children: [] }]
  assert.throws(() => parseDocument(body), /ordered.*真偽値/)
  body['doc-root'].children = [{ type: 'table', children: [{ type: 'table_row', children: [{ type: 'table_cell', header: 'yes', children: [] }] }] }]
  assert.throws(() => parseDocument(body), /header.*真偽値/)
  body['doc-root'].children = [{ type: 'paragraph', children: [{ type: 'text', text: 3 }] }]
  assert.throws(() => parseDocument(body), /text.*文字列/)
  body['doc-root'].children = null
  assert.throws(() => parseDocument(body), /children.*配列/)
})

test('loading uses an explicit asset URL with no-store and the caller abort signal', async (t) => {
  const fetchMock = t.mock.method(globalThis, 'fetch', async () => Response.json(fixture))
  const controller = new AbortController()
  assert.deepEqual(await loadDocument(urls, path, controller.signal), fixture)
  assert.deepEqual(fetchMock.mock.calls[0].arguments, ['/mock/body.json', { cache: 'no-store', signal: controller.signal }])
})

test('missing assets, HTTP failures and invalid JSON report the body source', async (t) => {
  const fetchMock = t.mock.method(globalThis, 'fetch', async () => new Response(null, { status: 404 }))
  await assert.rejects(loadDocument({}, path), /参照先.*document/)
  assert.equal(fetchMock.mock.callCount(), 0)
  await assert.rejects(loadDocument(urls, path), /document.*HTTP 404/)
  fetchMock.mock.mockImplementation(async () => new Response('{'))
  await assert.rejects(loadDocument(urls, path), /document.*JSON形式/)
})

test('a retry fetches updated content after an earlier failure', async (t) => {
  let response = new Response(null, { status: 503 })
  const fetchMock = t.mock.method(globalThis, 'fetch', async () => response)
  await assert.rejects(loadDocument(urls, path), /HTTP 503/)
  const updated = structuredClone(fixture)
  updated['doc-root'].heading.title = '更新した設定'
  response = Response.json(updated)
  assert.equal((await loadDocument(urls, path))['doc-root'].heading.title, '更新した設定')
  assert.equal(fetchMock.mock.callCount(), 2)
})

test('load failures identify the field without exposing paths, types or exception details', async (t) => {
  const secret = 'private-source'
  const files = { [secret]: '/mock/' + secret }
  t.mock.method(globalThis, 'fetch', async () => { throw new Error(secret, { cause: new Error(secret) }) })
  await assert.rejects(loadDocument(files, secret), error => error instanceof Error &&
    error.message.includes('document') && !error.message.includes(secret) && !error.cause)
  assert.throws(() => parseDocument({ schema_version: 1, 'doc-root': { type: secret } }), error =>
    error instanceof Error && error.message.includes('doc-root.type') && !error.message.includes(secret))
})

test('an aborted body request retains the abort error for the viewer cleanup', async (t) => {
  t.mock.method(globalThis, 'fetch', async (_url, options) => {
    options?.signal?.throwIfAborted()
    return Response.json(fixture)
  })
  const controller = new AbortController()
  controller.abort()
  await assert.rejects(loadDocument(urls, path, controller.signal), { name: 'AbortError' })
})
