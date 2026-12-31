import assert from 'node:assert/strict'
import { test } from 'node:test'
import { affectedDocuments, candidateKey, destinationProblem, downloadDocuments, editProblem, unresolved } from '../src/reader/transfer.ts'
import { applyUpload, cancelUpload, downloadFile, prepareDownload, previewUpload, transferProblem, uploadFile,
  type Decision, type Preview, type PreviewItem } from '../src/reader/transferApi.ts'
import type { Entry } from '../src/reader/types.ts'

const workshop = { id: 'one', key: 'w', title: '作業場' }
const book: Entry = { key: 'b', kind: 'book', parent: null, workshop: 'w', scope: null, title: '本', id: null }
const page: Entry = { ...book, key: 'p', parent: 'b', kind: 'page', title: 'ページ' }
const child = { ...page, key: 'child', parent: 'p' }
const tag: Entry = { ...book, key: 't', kind: 'tag', parent: 'b', scope: 'book' }
const local: Entry = { ...tag, key: 'local', parent: null, scope: 'workshop' }
const item: PreviewItem = {
  entry: page, source: 'p1', action: 'merge', candidates: [page], can_merge: true,
  current: null, incoming: null, result: null,
  conflicts: ['a', 'b'].map(key => ({ key, label: key, diff: [] })),
}
const preview: Preview = { items: [item], images: 1, plan_id: null, warnings: [] }

test('the archive root, not the filename, determines possible destinations', () => {
  const targets = [null, book, page, tag]
  const allowed = (root: Entry) => targets.filter(target => !destinationProblem(root, target))
  assert.deepEqual(allowed(book), [null])
  assert.deepEqual(allowed(page), [book, page])
  assert.deepEqual(allowed(tag), [null, book])
  assert.deepEqual(allowed(local), [null, book])
})

test('the download guard includes descendants and possibly referenced tags but excludes other books', () => {
  const tree = { workshop, entries: [child, tag, page, book, local, { ...book, key: 'other' },
    { ...page, key: 'sibling' }, { ...tag, key: 'other-tag', parent: 'other' }] }
  assert.deepEqual(downloadDocuments(book, tree, false), new Set(['b', 'p', 'child', 'sibling', 't']))
  assert.deepEqual(downloadDocuments(page, tree, true), new Set(['p', 'child', 'local', 't']))
  assert.deepEqual(downloadDocuments(tag, tree, true), new Set(['t']))
})

test('saving, pending, dirty or not yet loaded editors must not be replaced', () => {
  const clean = { phase: 'ready' as const, saving: false, pending: false, dirty: false, conflict: null }
  assert.equal(editProblem(clean), '')
  assert.match(editProblem({ ...clean, dirty: true }), /未保存/)
  assert.match(editProblem({ ...clean, saving: true, pending: true, dirty: true }), /保存中/)
  assert.match(editProblem({ ...clean, pending: true }), /未確認/)
  assert.ok(editProblem({ ...clean, phase: 'loading' }))
  assert.ok(editProblem({ ...clean, phase: 'error' }))
})

test('multiple candidates need an explicit target and partial conflict decisions remain unresolved', () => {
  const multiple = { ...item, candidates: [page, child] }
  const partial: Decision = { source: item.source, action: 'merge', target: child.key, choices: { a: 'current' } }
  assert.equal(candidateKey(item), page.key)
  assert.equal(candidateKey(multiple), undefined)
  assert.equal(candidateKey(multiple, partial), child.key)
  assert.equal(unresolved(multiple, partial), true)
  assert.equal(unresolved(multiple, { ...partial, choices: { ...partial.choices, b: 'incoming' } }), false)
  assert.equal(unresolved({ ...multiple, action: 'conflict' }), true)
  const decisions = new Map([[item.source, partial]])
  assert.ok(affectedDocuments({ ...preview, items: [multiple] }, decisions).has(child.key))
  assert.deepEqual(affectedDocuments({ ...preview, items: [{ ...multiple, action: 'copy' }] }, decisions), new Set())
})

test('transfer sends the original File, JSON options and same-origin credentials, including on retries and cancel', async t => {
  const requests: { path: string; init: RequestInit }[] = []
  const signal = new AbortController().signal
  const file = new File(['raw'], 'test.sarcpage', { type: 'text/plain' })
  const options = { target_key: null, workshop_key: 'w', reflect_workshop_tags: false, decisions: [] }
  const command = { plan_id: 'plan', request_id: crypto.randomUUID() }
  let failed = false
  t.mock.method(globalThis, 'fetch', async (path: string, init: RequestInit) => {
    requests.push({ path, init })
    if (path.endsWith('/cancel')) return new Response(null, { status: 204 })
    if (path.endsWith('/apply') && !failed) {
      failed = true
      throw new TypeError('offline')
    }
    if (!init.method) return new Response(file)
    return Response.json({ id: 'a/b' })
  })
  const download = await prepareDownload('p', true, signal)
  assert.equal(await (await downloadFile(download.id, signal)).text(), 'raw')
  const upload = await uploadFile(file, signal)
  await previewUpload(upload.id, options, signal)
  await assert.rejects(applyUpload(upload.id, command, signal), /offline/)
  await applyUpload(upload.id, command, signal)
  await cancelUpload(upload.id)
  assert.deepEqual(requests.map(row => row.path), ['/api/v1/document-downloads', '/api/v1/document-downloads/a%2Fb',
    '/api/v1/document-uploads', '/api/v1/document-uploads/a%2Fb/preview', '/api/v1/document-uploads/a%2Fb/apply',
    '/api/v1/document-uploads/a%2Fb/apply', '/api/v1/document-uploads/a%2Fb/cancel'])
  for (const { init } of requests) {
    assert.equal(init.credentials, 'same-origin')
    assert.equal(init.cache, 'no-store')
    if (init.body) {
      assert.equal(init.method, 'POST')
      const headers = new Headers(init.headers)
      assert.equal(headers.get('X-SousARC-CSRF'), '1')
      assert.equal(headers.get('Content-Type'), init.body === file ? 'application/octet-stream' : 'application/json')
    }
  }
  assert.equal(requests[2].init.body, file)
  assert.deepEqual(JSON.parse(String(requests[0].init.body)), { key: 'p', format: 'ssdf', include_workshop_tags: true })
  assert.deepEqual(JSON.parse(String(requests[3].init.body)), options)
  assert.equal(requests[4].init.body, requests[5].init.body)
  assert.deepEqual(JSON.parse(String(requests[5].init.body)), command)
})

test('expiry and errors are handled on attachment GET as well as POST, stale responses are ignored', async t => {
  const controller = new AbortController()
  const target = new EventTarget()
  const expired = t.mock.fn()
  target.addEventListener('sousarc-session-expired', expired)
  Object.defineProperty(globalThis, 'window', { value: target, configurable: true })
  t.after(() => { Reflect.deleteProperty(globalThis, 'window') })
  let status = 401
  t.mock.method(globalThis, 'fetch', async () => Response.json({ error: 'private detail\n\u001b[31m' }, { status }))
  await assert.rejects(downloadFile('d', controller.signal), { status })
  await assert.rejects(prepareDownload('d', false, controller.signal), { status })
  assert.equal(expired.mock.callCount(), 2)
  for (status of [400, 403, 404, 409, 413, 415]) {
    await assert.rejects(downloadFile('d', controller.signal), error => {
      assert.equal(transferProblem(error).includes('private detail'), false)
      assert.equal(JSON.stringify(error).includes('private detail'), false)
      return true
    })
  }
  status = 401
  controller.abort()
  await assert.rejects(downloadFile('d', controller.signal), { name: 'AbortError' })
  assert.equal(expired.mock.callCount(), 2)
})
