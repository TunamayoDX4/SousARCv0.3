import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { createReaderApi, readerRoutes } from '../src/reader/api.ts'
import { clearReadAddress, documentUrl, readAddress, readDocumentAddress, updateReadAddress } from '../src/reader/documentAddress.ts'
import { moveLayout, paneFor } from '../src/reader/layout.ts'
import { addTab, initialTabs, reference, updateTab, type Tabs } from '../src/reader/tabs.ts'
import { applySavedEntry, countEntries, groupEntries } from '../src/reader/tree.ts'
import type { DocumentHeader, Entry } from '../src/reader/types.ts'
import { headerActions, useUpdateDocument } from '../src/reader/useEditorActions.ts'

test('builds routes for workshop, document, tag, and both search scopes', () => {
  assert.equal(readerRoutes.workshops, '/workshops')
  assert.equal(readerRoutes.tree('workshop/a'), '/workshops/workshop%2Fa/tree?order_versions=true')
  assert.equal(readerRoutes.reorder('workshop/a'), '/workshops/workshop%2Fa/tree/reorder')
  assert.equal(readerRoutes.movePage('workshop/a'), '/workshops/workshop%2Fa/tree/move-page')
  assert.equal(readerRoutes.moveEntries('workshop/a'), '/workshops/workshop%2Fa/tree/move-entries')
  assert.equal(readerRoutes.document('page/a'), '/documents/page%2Fa')
  assert.equal(readerRoutes.collection('page/a', ['title', 'tags']), '/documents/page%2Fa/collection')
  assert.equal(readerRoutes.collection('page/a', ['overview']), '/documents/page%2Fa/collection?include=overview')
  assert.equal(readerRoutes.collection('page/a', ['snippet']), '/documents/page%2Fa/collection?include=snippet')
  assert.equal(readerRoutes.collection('page/a', ['snippet', 'overview']), '/documents/page%2Fa/collection?include=overview,snippet')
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

test('reads SSDF fragments only alongside a valid read parameter', () => {
  const origin = 'https://example.test'
  const path = 'owner/work/book/page'
  const anchor = 'AAAAAAAAAAA'
  const url = new URL(documentUrl(path, origin, anchor))
  assert.deepEqual(readDocumentAddress(url.search, url.hash), { path, anchor })
  assert.equal(readDocumentAddress('?other=value', url.hash), null)
  assert.deepEqual(readDocumentAddress('?read=', url.hash), { path: '', anchor: null })
  assert.deepEqual(readDocumentAddress('?read=one&read=two', url.hash), { path: '', anchor: null })
  for (const hash of ['', '#section', '#AAAAAAAAAAB', '#auth=email&flow_id=registration']) {
    assert.deepEqual(readDocumentAddress(url.search, hash), { path, anchor: null })
  }
})

test('rewrites the read path while retaining fragments and leaves standalone anchors alone', t => {
  let href = ''
  const historyState = { key: 'history' }
  for (const [key, value] of Object.entries({
    location: { get href() { return href } },
    history: { state: historyState, replaceState(state: unknown, _title: string, url: URL) {
      assert.strictEqual(state, historyState)
      href = url.href
    } },
  })) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { configurable: true, value })
    t.after(() => {
      if (original) Object.defineProperty(globalThis, key, original)
      else Reflect.deleteProperty(globalThis, key)
    })
  }
  for (const hash of ['#AAAAAAAAAAA', '#auth=email&flow_id=registration', '#unrelated']) {
    href = 'https://example.test/?read=old&other=value' + hash
    updateReadAddress('owner/work/new')
    assert.equal(readAddress(new URL(href).search), 'owner/work/new')
    assert.equal(new URL(href).hash, hash)
    assert.equal(new URL(href).searchParams.get('other'), 'value')
  }
  href = 'https://example.test/#AAAAAAAAAAA'
  clearReadAddress()
  assert.equal(href, 'https://example.test/#AAAAAAAAAAA')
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
  }, async path => String(path).endsWith('/old') ? msgpack() : new Response(new Uint8Array([145]), {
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

test('header permissions independently bind each editor action to the tab and pane that rendered it', () => {
  const parent = entry('parent', 'page', 'book')
  const header: DocumentHeader = { entry: parent, tags: [], breadcrumbs: [], summary: null,
    can_create_child_page: true, can_update_document: true }
  let state = updateTab(addTab(initialTabs(), 'workshop'), 1, { selection: reference(parent), workshop: 'workshop' })
  state = { ...state, layout: moveLayout(state.layout, 2, { kind: 'split', pane: 1, edge: 'right' }) }
  const source = state.tabs[0]
  const trigger = {} as HTMLButtonElement
  let requested: { source: number; parent: Entry; trigger: HTMLButtonElement } | undefined
  const change = (transition: (s: Tabs) => Tabs) => { state = transition(state) }
  function buttons(info: DocumentHeader | null) {
    let actions!: ReturnType<typeof headerActions>
    function Header() {
      const update = useUpdateDocument(change)
      actions = headerActions(info, (parent, trigger) => { requested = { source: source.id, parent, trigger } },
        target => update(source, target))
      return null
    }
    renderToStaticMarkup(createElement(Header))
    return actions
  }
  for (const info of [null, { entry: parent } as DocumentHeader,
    { ...header, can_create_child_page: false, can_update_document: false }]) {
    assert.deepEqual(buttons(info), { createChild: undefined, update: undefined })
  }
  const create = buttons({ ...header, can_update_document: false })
  assert.equal(create.update, undefined)
  create.createChild!(trigger)
  assert.deepEqual(requested, { source: source.id, parent, trigger })
  assert.deepEqual(paneFor(state.layout, source.id)?.tabs, [1])
  assert.equal(state.active, 2)

  const update = buttons({ ...header, can_create_child_page: false })
  assert.equal(update.createChild, undefined)
  update.update!()
  assert.equal(state.active, source.id)
  assert.equal(state.tabs.length, 2)
  assert.equal(state.tabs[0].editor?.mode, 'update')
  assert.equal(state.tabs[0].editor?.entry, parent)
  assert.equal(paneFor(state.layout, 2)?.active, 2)
})

test('a save receipt inserts a new child and replaces that entry on later saves', () => {
  const book = entry('book', 'book', null)
  const child = entry('child', 'page', 'book')
  const first = entry('first', 'page', book.key)
  const tag = entry('local-tag', 'tag', book.key, 'book')
  const tree = { workshop: { key: 'workshop', id: 'work', title: 'Workshop' }, entries: [book, first, tag] }
  const created = applySavedEntry(tree, child)
  assert.deepEqual(groupEntries(created.entries).get(book.key), [first, child, tag])
  const renamed = { ...child, title: 'renamed' }
  assert.deepEqual(groupEntries(applySavedEntry(created, renamed).entries).get(book.key), [first, renamed, tag])
  const moved = { ...created, entries: created.entries.map(item => item.key === child.key ? { ...item, parent: first.key } : item) }
  assert.deepEqual(groupEntries(applySavedEntry(moved, renamed).entries).get(first.key), [{ ...renamed, parent: first.key }])
  assert.equal(applySavedEntry(created, { ...renamed, workshop: 'elsewhere' }), created)
})

test('groups nested pages and tags in document order, including entries without a visible parent', () => {
  const book = entry('book', 'book', null)
  const page = entry('page', 'page', book.key)
  const child = entry('child', 'page', page.key)
  const nextPage = entry('next', 'page', book.key)
  const bookTag = entry('book-tag', 'tag', book.key, 'book')
  const globalTag = entry('global', 'tag', null, 'global')
  const visiblePage = entry('visible', 'page', 'unlisted')

  const groups = groupEntries([book, page, bookTag, child, nextPage, globalTag, visiblePage])
  assert.deepEqual(groups.get(null), [book, visiblePage, globalTag])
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
