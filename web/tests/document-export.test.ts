import assert from 'node:assert/strict'
import { test } from 'node:test'
import { exportDocuments, exportFilename, exportProblem, exportSelection, moveDocument } from '../src/reader/documentExport.ts'
import { documentMenu, type ExportTarget, type MenuActions } from '../src/reader/documentMenu.ts'
import { editProblem } from '../src/reader/transfer.ts'
import { groupEntries } from '../src/reader/tree.ts'
import { treeOrder } from '../src/reader/treeSelection.ts'
import type { Entry } from '../src/reader/types.ts'

const workshop = { id: 'one', key: 'w', title: '作業場' }
const book: Entry = { key: 'b', kind: 'book', parent: null, workshop: 'w', scope: null, title: '本', id: null }
const page: Entry = { ...book, key: 'p', parent: 'b', kind: 'page', title: 'ページ' }
const child = { ...page, key: 'child', parent: 'p' }
const other = { ...book, key: 'other' }
const tag: Entry = { ...book, key: 't', kind: 'tag', parent: 'b', scope: 'book' }
const global: Entry = { ...tag, key: 'global', parent: null, scope: 'global', workshop: null }
const sibling = { ...page, key: 'sibling' }
const order = treeOrder(groupEntries([tag, global, page, sibling, child, book, other]))

test('Markdown export is opt-in on both menus and uses the clicked workshop even for a global Tag', () => {
  const noop = () => {}
  const actions: MenuActions = { permissions: null, navigate: noop, split: () => false,
    create: noop, link: noop, clip: noop, remove: noop, transfer: noop, trash: noop }
  for (const area of ['tree', 'document'] as const) {
    for (const entry of [book, page, tag, global]) {
      const target = { area, entry, book, workshop, sourceId: 1 }
      const invoked: ExportTarget[] = []
      const item = (a: MenuActions) => documentMenu(target, a)
        .find(row => row.kind === 'action' && row.label === 'Markdown 一括出力')
      assert.equal(item(actions), undefined)
      const command = item({ ...actions, batchExport: input => invoked.push(input) })
      assert.equal(command?.kind, 'action')
      assert.equal(command.disabled, false)
      command.run()
      assert.deepEqual(invoked, [{ entry, workshop }])
    }
  }
})

test('root includes exactly the Book or Page subtree in tree order, never its tags', () => {
  assert.deepEqual(exportSelection(order, { root: 'b' }), [book, page, child, sibling])
  assert.deepEqual(exportSelection(order, { root: 'p' }), [page, child])
  for (const root of ['t', 'global', 'missing']) assert.deepEqual(exportSelection(order, { root }), [])
})

test('individual selections keep caller order, reject stale and duplicate keys and move without mutating', () => {
  const keys = ['t', 'p', 'global', 'b']
  assert.deepEqual(exportSelection(order, { keys }), [tag, page, global, book])
  const next = moveDocument(keys, 1, -1)
  assert.deepEqual(next, ['p', 't', 'global', 'b'])
  assert.deepEqual(moveDocument(next, 0, 1), keys)
  assert.equal(moveDocument(keys, 0, -1), keys)
  assert.equal(moveDocument(keys, 3, 1), keys)
  for (const invalid of [[], ['p', 'p'], ['missing', 'p']]) assert.deepEqual(exportSelection(order, { keys: invalid }), [])
})

test('the shared save guard blocks even a clean editor with a conflict', () => {
  const conflict = { entry: page, revision: '2', body: null }
  assert.match(editProblem({ phase: 'ready', saving: false, pending: false, dirty: false, conflict }), /競合/)
})

test('download names preserve titles while excluding path separators, extensions, bidi and device names', () => {
  assert.equal(exportFilename('設定-2'), 'Markdown-設定-2.zip')
  assert.equal(exportFilename('CON'), 'Markdown-CON.zip')
  assert.equal(exportFilename('../a\\b\u202e.exe'), 'Markdown-___a_b__exe.zip')
  assert.equal(exportFilename('題'.repeat(90)), 'Markdown-' + '題'.repeat(48) + '.zip')
})

const resolved = { root: 'p', resolution: 'resolved', strict: false } as const
const zip = { 'Content-Type': 'application/zip', 'X-SousARC-Diagnostics': '2' }
const signal = new AbortController().signal

test('QUERY uses same-origin JSON with CSRF, preserves ZIP bytes and reads actual file and diagnostic counts', async t => {
  // Only the local signature and the end record are used to count entries. E2E opens the complete archive.
  const bytes = Buffer.alloc(80)
  bytes.writeUInt32LE(0x04034b50)
  bytes.writeUInt32LE(0x06054b50, bytes.length - 22)
  bytes.writeUInt16LE(5, bytes.length - 12)
  const requests: object[] = []
  t.mock.method(globalThis, 'fetch', async (path: string, init: RequestInit) => {
    assert.equal(path, '/api/v1/document-exports')
    assert.equal(init.method, 'QUERY')
    assert.equal(init.credentials, 'same-origin')
    assert.equal(init.redirect, 'error')
    assert.equal(init.cache, 'no-store')
    assert.equal(init.signal, signal)
    const headers = new Headers(init.headers)
    assert.equal(headers.get('Content-Type'), 'application/json')
    assert.equal(headers.get('X-SousARC-CSRF'), '1')
    requests.push(JSON.parse(String(init.body)))
    return new Response(bytes, { headers: zip })
  })
  const source = { keys: ['t', 'p'], resolution: 'source' as const, strict: false }
  for (const input of [resolved, source]) {
    const result = await exportDocuments(input, signal)
    assert.ok('file' in result)
    assert.equal(result.diagnostics, 2)
    assert.equal(result.count, input === source ? 2 : 4)
    assert.deepEqual(Buffer.from(await result.file.arrayBuffer()), bytes)
  }
  assert.deepEqual(requests, [resolved, source])
})

test('strict diagnostics retain document and node location, HTTP errors do not return downloads', async t => {
  const diagnostics = [{ key: 'p', node_handle: 'broken0000A', issue: 'formula' }]
  let status = 422
  t.mock.method(globalThis, 'fetch', async () => Response.json({ error: 'unresolved', diagnostics }, { status }))
  assert.deepEqual(await exportDocuments({ ...resolved, strict: true }, signal), { diagnostics })
  for (const [code, message] of [[403, '権限'], [404, '開けません'], [409, '更新'], [413, '上限'],
    [429, '混み合って'], [504, '時間切れ']] as const) {
    status = code
    await assert.rejects(exportDocuments(resolved, signal), error => exportProblem(error).includes(message))
  }
})

test('reject malformed downloads and oversized bodies, ignore late responses after cancel', async t => {
  let response = new Response('login')
  t.mock.method(globalThis, 'fetch', async () => response)
  await assert.rejects(exportDocuments(resolved, signal))
  response = new Response('partial', { headers: zip })
  await assert.rejects(exportDocuments(resolved, signal), /ZIP/)
  response = new Response(null, { headers: { ...zip, 'Content-Length': String(32 * 1024 * 1024 + 1) } })
  await assert.rejects(exportDocuments(resolved, signal), RangeError)
  const controller = new AbortController()
  const pending = exportDocuments(resolved, controller.signal)
  controller.abort()
  await assert.rejects(pending, { name: 'AbortError' })
})
