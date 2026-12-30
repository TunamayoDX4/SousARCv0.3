import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createEditorApi, EditorInputError } from '../src/editor/editorApi.ts'
import type { Entry } from '../src/reader/types.ts'

const entry: Entry = { key: 'k/a', kind: 'page', id: null, title: '原稿', parent: 'p/a', workshop: 'w', scope: null }
const tag: Entry = { ...entry, key: '00000000-0000-4000-8000-000000000001', kind: 'tag', scope: 'global' }
const snapshot = { entry, body: null, revision: '3', short_summary: '交換札', overview_markdown: '## 仕組み', tags: [tag] }
const receipt = { entry, revision: '4' }
const wire = new Uint8Array([129, 160, 192])
const response = () => new Response(wire, { headers: { 'Content-Type': 'application/msgpack; charset=binary' } })
const signal = new AbortController().signal

test('loads the keyed snapshot and writes a CSRF-protected MessagePack update', async () => {
  const requests: { path: string; options: RequestInit | undefined }[] = []
  const formats: string[] = []
  const payload = { request_id: 'request', base_revision: '3', short_summary: '', overview_markdown: '# 次稿', tag_changes: { [tag.key]: false } }
  const api = createEditorApi(async (kind, bytes) => {
    formats.push(kind)
    assert.deepEqual(bytes, wire)
    return kind === 'editSnapshot' ? snapshot : receipt
  }, async (mode, value) => {
    assert.equal(mode, 'update')
    assert.equal(value, payload)
    return wire
  }, async (path, options) => {
    requests.push({ path: String(path), options })
    return response()
  })
  assert.deepEqual(await api.load(entry.key, signal), snapshot)
  assert.deepEqual(await api.write({ mode: 'update', key: entry.key, payload }, signal), receipt)
  assert.deepEqual(formats, ['editSnapshot', 'saveReceipt'])
  assert.deepEqual(requests.map(({ path }) => path), ['/api/v1/documents/k%2Fa/edit?include_tags=true', '/api/v1/documents/k%2Fa/edit'])
  const [read, write] = requests.map(row => row.options!)
  for (const options of [read, write]) {
    assert.equal(options.credentials, 'same-origin')
    assert.equal(options.cache, 'no-store')
    assert.equal(options.signal, signal)
    assert.equal(new Headers(options.headers).get('Accept'), 'application/msgpack')
  }
  assert.equal(read.method, 'GET')
  assert.equal(read.body, undefined)
  assert.equal(write.method, 'POST')
  assert.deepEqual(write.body, wire)
  assert.equal(new Headers(write.headers).get('Content-Type'), 'application/msgpack')
  assert.equal(new Headers(write.headers).get('X-SousARC-CSRF'), '1')
})

test('loads create permission from the reader header and rejects a receipt for a different parent', async () => {
  let allowed = false
  const parent = { ...entry, key: 'p/a', kind: 'book' }
  const paths: string[] = []
  const api = createEditorApi(async kind => kind === 'documentHeader'
    ? { entry: parent, can_create_child_page: allowed }
    : { entry: { ...entry, parent: 'other' }, revision: '1' },
  async () => wire, async path => { paths.push(String(path)); return response() })
  await assert.rejects(api.parent(parent.key, signal), { status: 403 })
  allowed = true
  assert.deepEqual(await api.parent(parent.key, signal), parent)
  await assert.rejects(api.write({ mode: 'create', payload: {
    parent_key: parent.key, request_id: 'r', id: null, title: '原稿',
    body: { schema_version: 9, 'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [] } },
  } }, signal), /receipt/)
  assert.deepEqual(paths, ['/api/v1/document-header?key=p%2Fa', '/api/v1/document-header?key=p%2Fa', '/api/v1/pages'])
})

test('separates failed local validation, rejected writes and interrupted responses', async () => {
  const command = { mode: 'update', key: entry.key, payload: { request_id: 'a', base_revision: '3', title: 'b' } } as const
  const invalid = createEditorApi(async () => receipt, async () => { throw new Error('empty heading') },
    async () => assert.fail('invalid input must not send an HTTP request'))
  await assert.rejects(invalid.write(command, signal), error =>
    error instanceof EditorInputError && !error.message.includes('empty heading') && error.message.includes('再試行'))
  const rejected = createEditorApi(async () => receipt, async () => wire, async () => new Response(null, { status: 409 }))
  await assert.rejects(rejected.write(command, signal), { status: 409 })
  const nonbinary = createEditorApi(async () => assert.fail(), async () => wire, async () => new Response('unexpected'))
  await assert.rejects(nonbinary.load(entry.key, signal), /MessagePack/)
  const controller = new AbortController()
  const started = Promise.withResolvers<void>()
  const finish = Promise.withResolvers<unknown>()
  const delayed = createEditorApi(async () => { started.resolve(); return finish.promise }, async () => wire, async () => response())
  const reading = delayed.load(entry.key, controller.signal)
  await started.promise
  controller.abort()
  finish.resolve(snapshot)
  await assert.rejects(reading, { name: 'AbortError' })
})

test('receipt lookup uses the original scope and request ID without serializing old SSDF', async () => {
  const command = { mode: 'update', key: entry.key, payload: { request_id: 'lost+id', base_revision: '3' } } as const
  let status = 200
  const api = createEditorApi(async kind => {
    assert.equal(kind, 'saveReceipt')
    return receipt
  }, async () => assert.fail('unexpected POST'), async (path, options) => {
    assert.equal(path, '/api/v1/documents/k%2Fa/edit-receipt?mode=update&request_id=lost%2Bid')
    assert.equal(options?.method, 'GET')
    assert.equal(options?.cache, 'no-store')
    assert.equal(options?.body, undefined)
    return status === 200 ? response() : new Response(null, { status })
  })
  assert.deepEqual(await api.findReceipt(command, signal), receipt)
  status = 204
  assert.equal(await api.findReceipt(command, signal), null)
  status = 409
  await assert.rejects(api.findReceipt(command, signal), { status: 409 })
})
