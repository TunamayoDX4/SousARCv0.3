import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createReaderApi, readerRoutes } from '../src/reader/api.ts'
import { documentUrl, readAddress } from '../src/reader/documentAddress.ts'
import { countEntries, groupEntries } from '../src/reader/tree.ts'
import type { Entry } from '../src/reader/types.ts'

test('builds routes for workshop, document, tag, and both search scopes', () => {
  assert.equal(readerRoutes.workshops, '/workshops')
  assert.equal(readerRoutes.tree('workshop/a'), '/workshops/workshop%2Fa/tree')
  assert.equal(readerRoutes.document('page/a'), '/documents/page%2Fa')
  assert.equal(readerRoutes.entries('tag/a'), '/tags/tag%2Fa/documents')

  const query = '交換札 & 受け取る'
  const scoped = new URL(readerRoutes.hits(query, 'workshop/a'), 'https://example.test')
  assert.equal(scoped.pathname, '/search')
  assert.equal(scoped.searchParams.get('q'), query)
  assert.equal(scoped.searchParams.get('workshop'), 'workshop/a')

  const across = new URL(readerRoutes.hits(query, null), 'https://example.test')
  assert.equal(across.searchParams.get('q'), query)
  assert.equal(across.searchParams.has('workshop'), false)
})

test('copies the complete hierarchy in a same-origin URL and forwards it for resolution', () => {
  const path = 'owner/sousarc/book/@01a1cdde-1b0b-785f-8e2f-24c05700a1e5'
  const url = new URL(documentUrl(path, 'https://example.test:1443'))
  assert.equal(url.origin, 'https://example.test:1443')
  assert.equal(url.pathname, '/')
  assert.equal(readAddress(url.search), path)
  const resolution = new URL(readerRoutes.resolveAddress(path), url.origin)
  assert.equal(resolution.pathname, '/document-header')
  assert.equal(resolution.searchParams.get('path'), path)
  assert.equal(readerRoutes.documentHeader('uuid'), '/document-header?key=uuid')
  assert.equal(readAddress('?other=value'), null)
  assert.equal(readAddress('?read='), '')
  assert.equal(readAddress('?read=first&read=second'), '')
})

function msgpack() {
  return new Response(new Uint8Array([144]), { headers: { 'Content-Type': 'application/msgpack' } })
}

test('requests private data without caching and forwards MessagePack bytes to the decoder', async () => {
  const signal = new AbortController().signal
  const payload = [{ key: 'workshop', id: 'library', title: 'Library' }]
  const get = createReaderApi(async (kind, bytes) => {
    assert.equal(kind, 'workshops')
    assert.deepEqual(bytes, new Uint8Array([144]))
    return payload
  }, async (path, options) => {
    assert.equal(path, '/api/v1/workshops')
    assert.equal(options?.credentials, 'same-origin')
    assert.equal(options?.cache, 'no-store')
    assert.equal(new Headers(options?.headers).get('Accept'), 'application/msgpack')
    assert.equal(options?.signal, signal)
    return msgpack()
  })
  assert.strictEqual(await get('workshops', readerRoutes.workshops, signal), payload)
})

test('treats a document 204 as empty and propagates HTTP and decoding failures', async () => {
  const signal = new AbortController().signal
  let response = new Response(null, { status: 204 })
  const get = createReaderApi(async () => {
    throw new Error('malformed DTO')
  }, async () => response)

  assert.equal(await get('document', readerRoutes.document('empty'), signal), null)
  await assert.rejects(get('hits', readerRoutes.hits('q', null), signal), /HTTP 204/)
  response = new Response(null, { status: 404 })
  await assert.rejects(get('document', readerRoutes.document('missing'), signal), /HTTP 404/)
  response = new Response('{}', { headers: { 'Content-Type': 'application/json' } })
  await assert.rejects(get('workshops', readerRoutes.workshops, signal), /Expected MessagePack/)
  response = msgpack()
  await assert.rejects(get('document', readerRoutes.document('broken'), signal), /malformed DTO/)
})

test('drops a response that arrives after cancelling the request', async () => {
  const controller = new AbortController()
  const delayedResponse = Promise.withResolvers<Response>()
  const get = createReaderApi(async () => assert.fail('cancelled responses must not be decoded'),
    async () => delayedResponse.promise)
  const outcome = get('document', readerRoutes.document('old'), controller.signal)
  controller.abort()
  delayedResponse.resolve(msgpack())
  await assert.rejects(outcome, { name: 'AbortError' })
})

test('drops a decoder result after cancellation during decoding', async () => {
  const controller = new AbortController()
  const decoding = Promise.withResolvers<void>()
  const delayedDto = Promise.withResolvers<object>()
  const get = createReaderApi(async (_kind, bytes) => {
    if (bytes[0] !== 144) return []
    decoding.resolve()
    return delayedDto.promise
  }, async path => path.endsWith('/old') ? msgpack() : new Response(new Uint8Array([145]), {
    headers: { 'Content-Type': 'application/msgpack' },
  }))
  const stale = get('document', readerRoutes.document('old'), controller.signal)
  await decoding.promise

  controller.abort()
  const fresh = await get('entries', readerRoutes.entries('tag'), new AbortController().signal)
  delayedDto.resolve({ 'doc-root': {} })
  await assert.rejects(stale, { name: 'AbortError' })
  assert.deepEqual(fresh, [])
})

function entry(key: string, kind: Entry['kind'], parent: string | null, scope: Entry['scope'] = null): Entry {
  return { key, kind, id: null, title: key, parent, workshop: scope === 'global' ? null : 'workshop', scope }
}

test('groups nested pages and tags in document order, including entries without a visible parent', () => {
  const book = entry('book', 'book', null)
  const page = entry('page', 'page', book.key)
  const child = entry('child', 'page', page.key)
  const nextPage = entry('next', 'page', book.key)
  const bookTag = entry('book-tag', 'tag', book.key, 'book')
  const globalTag = entry('global', 'tag', null, 'global')
  const visiblePage = entry('visible', 'page', 'unlisted')

  const groups = groupEntries([book, page, child, nextPage, bookTag, globalTag, visiblePage])
  assert.deepEqual(groups.get(null), [book, globalTag, visiblePage])
  assert.deepEqual(groups.get(book.key), [page, nextPage, bookTag])
  assert.deepEqual(groups.get(page.key), [child])
})

test('counts the bookshelf sample and recalculates when a page branch is removed', () => {
  const book = entry('sprites-ideas', 'book', null)
  const life = entry('sprites-life', 'page', book.key)
  const childcare = entry('sprites-childcare', 'page', life.key)
  const culture = entry('sprites-culture', 'page', book.key)
  const bookTag = entry('sprites-setting', 'tag', book.key, 'book')
  const workshopTag = entry('workshop-tag', 'tag', null, 'workshop')
  const globalTag = entry('global-tag', 'tag', null, 'global')
  const remaining = [book, life, childcare, bookTag, workshopTag, globalTag]
  const cultureChildren = ['education', 'technology', 'money'].map(id => entry(`sprites-${id}`, 'page', culture.key))

  const counts = countEntries(groupEntries([...remaining, culture, ...cultureChildren]))
  assert.deepEqual(counts.get(book.key), { directPages: 2, documents: 7, documentsWithTags: 8 })
  assert.deepEqual(counts.get(life.key), { directPages: 1, documents: 2 })
  assert.deepEqual(counts.get(culture.key), { directPages: 3, documents: 4 })
  assert.deepEqual(counts.get(childcare.key), { directPages: 0, documents: 1 })
  for (const tag of [bookTag, workshopTag, globalTag]) assert.equal(counts.has(tag.key), false)

  const updated = countEntries(groupEntries(remaining))
  assert.deepEqual(updated.get(book.key), { directPages: 1, documents: 3, documentsWithTags: 4 })
  assert.equal(updated.has(culture.key), false)
})

test('counts each empty or tag-only book independently', () => {
  const empty = entry('empty', 'book', null)
  const tagsOnly = entry('tags-only', 'book', null)
  const tag = entry('tag', 'tag', tagsOnly.key, 'book')
  const counts = countEntries(groupEntries([empty, tagsOnly, tag]))
  assert.deepEqual(counts.get(empty.key), { directPages: 0, documents: 1, documentsWithTags: 1 })
  assert.deepEqual(counts.get(tagsOnly.key), { directPages: 0, documents: 1, documentsWithTags: 2 })
})
