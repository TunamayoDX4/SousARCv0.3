import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createReaderApi, readerRoutes } from '../src/reader/api.ts'
import { clearReadAddress, documentUrl } from '../src/reader/documentAddress.ts'
import { internalHref, readAnchor } from '../src/reader/documentLink.ts'
import { copyDocumentLink, hasAnchor, parseLinkSource, resolveLink } from '../src/reader/linkService.ts'
import type { DocumentBody } from '../src/reader/types.ts'

const origin = 'https://example.test:1443'
const path = 'owner/workshop/book/page'
const key = '01a1cdde-1b0b-785f-8e2f-24c05700a1e5'
const section = 'AAAAAAAAAAA'
const table = '_FbFaMe64-c'
const url = origin + '/?read=owner%2Fworkshop%2Fbook%2Fpage'
const body: DocumentBody = {
  schema_version: 9,
  'doc-root': {
    type: 'section', anchor: section, heading: { level: 1, title: '本文' },
    children: [{ type: 'quote', children: [{ type: 'list', ordered: false, children: [
      { type: 'list_item', children: [{ type: 'table', header: { metadata: { key: table }, settings: {} }, body: { rows: [] } }] },
    ] }] }],
  },
}

test('reader and SSDF destinations round trip with or without an anchor', () => {
  for (const anchor of [null, section, table]) {
    const suffix = anchor ? '#' + anchor : ''
    assert.equal(documentUrl(path, origin, anchor), url + suffix)
    assert.equal(internalHref(key, anchor), 'sarcdoc:' + key + suffix)
    assert.deepEqual(parseLinkSource(url + suffix, origin), { kind: 'address', path, anchor })
    const implicitRoot = origin + '?read=' + encodeURIComponent(path)
    assert.deepEqual(parseLinkSource(implicitRoot + suffix, origin), { kind: 'address', path, anchor })
    assert.deepEqual(parseLinkSource('sarcdoc:' + key + suffix, origin), { kind: 'document', key, anchor })
  }
  for (const href of [url.replace(':1443', ''), url.replace('https:', 'http:'), url.replace('/?', '/app?'),
    'https://example.org/?read=another%2Fbook#' + section, origin + '/?q=1#part', 'HTTP://other.test/']) {
    assert.deepEqual(parseLinkSource(href, origin), { kind: 'external', href })
  }
})

test('literal traversal and redundant slashes never identify the reader root', () => {
  for (const other of ['//', '/other/../', '/%2e/', '/./']) {
    const href = origin + other + '?read=' + encodeURIComponent(path)
    assert.deepEqual(parseLinkSource(href, origin), { kind: 'external', href })
  }
})

test('ambiguous, unsupported and malformed input stays on the regular paste path', () => {
  for (const text of [key, path, '本文 ' + url, url + '\n' + url, url + ' ' + url, 'javascript:alert(1)',
    'https://', 'https://bad host', 'https://bad\\host', origin + '/?read=', url + '&read=other', url + '#invalid',
    url + '#auth=email&flow_id=1', 'sarcdoc:' + key + '#AAAAAAAAAAB', 'sarcdoc:' + key + '\n']) {
    assert.equal(parseLinkSource(text, origin), null, text)
  }
  assert.equal(readAnchor('#auth=email'), null)
  assert.throws(() => documentUrl(path, origin, 'bad'))
  assert.throws(() => internalHref(key, 'bad'))
  assert.throws(() => internalHref(key + '#' + section, null))
})

test('only reader-owned hashes are removed along with the address', t => {
  const replaced: URL[] = []
  Object.assign(globalThis, { history: { replaceState: (_: unknown, __: string, next: URL) => replaced.push(next) } })
  t.after(() => Reflect.deleteProperty(globalThis, 'history'))
  t.after(() => Reflect.deleteProperty(globalThis, 'location'))
  for (const hash of ['#' + section, '#auth=email&flow_id=1', '#other']) {
    Object.assign(globalThis, { location: new URL(url + '&q=1' + hash) })
    clearReadAddress()
    assert.equal(replaced.at(-1)?.search, '?q=1')
    assert.equal(replaced.at(-1)?.hash, hash === '#' + section ? '' : hash)
  }
})

function fixture(content: DocumentBody | null = body, status = 200) {
  const calls: string[] = []
  const read = createReaderApi(async kind => kind === 'documentHeader' ? { entry: { key, title: '文書名' } } : content,
    async path => {
      calls.push(String(path).slice('/api/v1'.length))
      return new Response('', { status, headers: { 'Content-Type': 'application/msgpack' } })
    })
  return { read, calls }
}

test('resolve only fetches a body for anchors and checks nested tables as well as sections', async () => {
  const { read, calls } = fixture()
  const signal = new AbortController().signal
  const external = 'https://other.test/#abc'
  assert.deepEqual(await resolveLink(parseLinkSource(external, origin)!, signal, read), { href: external, label: external })
  assert.deepEqual(calls, [])
  const href = 'sarcdoc:' + key
  for (const [input, suffix] of [[url, ''], [href, '#' + section], [url, '#' + table]]) {
    assert.deepEqual(await resolveLink(parseLinkSource(input + suffix, origin)!, signal, read),
      { href: href + suffix, label: '文書名' })
  }
  assert.deepEqual(calls, [readerRoutes.resolveAddress(path), readerRoutes.documentHeader(key), readerRoutes.document(key),
    readerRoutes.resolveAddress(path), readerRoutes.document(key)])
  assert.ok(hasAnchor(body, section, 'section'))
  assert.equal(hasAnchor(body, table, 'section'), false)
})

test('unavailable documents or anchors and cancelled requests do not resolve', async () => {
  const source = parseLinkSource(url + '#' + table, origin)!
  const controller = new AbortController()
  for (const status of [403, 404, 503]) {
    await assert.rejects(resolveLink(source, controller.signal, fixture(body, status).read), { status })
  }
  await assert.rejects(resolveLink(source, controller.signal, fixture(null).read), /anchor/)
  await assert.rejects(resolveLink({ kind: 'document', key, anchor: 'BBBBBBBBBBA' }, controller.signal, fixture().read), /anchor/)
  controller.abort()
  const { read, calls } = fixture()
  await assert.rejects(resolveLink(source, controller.signal, read), { name: 'AbortError' })
  assert.deepEqual(calls, [])
})

test('clipboard rejection returns the same URL for manual copy', async t => {
  const breadcrumbs = path.split('/').map(segment => ({ segment, entry: null }))
  const writes: string[] = []
  Object.assign(globalThis, { location: new URL(origin) })
  t.after(() => Reflect.deleteProperty(globalThis, 'location'))
  Object.assign(navigator, { clipboard: { writeText: async (value: string) => { writes.push(value) } } })
  t.after(() => Reflect.deleteProperty(navigator, 'clipboard'))
  assert.deepEqual(await copyDocumentLink(breadcrumbs, section), { copied: true, url: url + '#' + section })
  assert.deepEqual(writes, [url + '#' + section])
  navigator.clipboard.writeText = async () => { throw new Error('denied') }
  assert.deepEqual(await copyDocumentLink(breadcrumbs, section), { copied: false, url: url + '#' + section })
})

test('a section or table inside nested frames can be selected as a link target', () => {
  const frames: DocumentBody = {
    schema_version: 9,
    'doc-root': { ...body['doc-root'], anchor: 'BBBBBBBBBBA', children: [
      { type: 'collapse', default_close: true, children: [{ type: 'box', kind: 'tip', children: [
        { ...body['doc-root'], heading: { level: 2, title: '節' } },
      ] }] },
    ] },
  }
  assert.ok(hasAnchor(frames, section, 'section'))
  assert.ok(hasAnchor(frames, table, 'table'))
  assert.equal(hasAnchor(frames, table, 'section'), false)
})
