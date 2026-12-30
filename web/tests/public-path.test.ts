import assert from 'node:assert/strict'
import { after, test, type TestContext } from 'node:test'
import type { BookSearchRequest } from '../src/reader/bookSearch.worker.ts'
import type { ReferenceRequest } from '../src/references/reference.worker.ts'

const origin = 'https://example.test:8443'
const prefix = '/apps/Arc-3'
const page = new URL(origin + prefix + '/?read=old#AAAAAAAAAAA')
const signal = new AbortController().signal

// Establish the window before loading the app, as the browser does on each navigation.
Object.assign(globalThis, { location: page, window: Object.assign(new EventTarget(), { location: page, setTimeout, clearTimeout }) })
after(() => {
  Reflect.deleteProperty(globalThis, 'location')
  Reflect.deleteProperty(globalThis, 'window')
})
const { apiPath, entryPath, publicPath, publicPathFromEntry, storageName } = await import('../src/publicPath.ts')

function install(t: TestContext, name: string, value: unknown) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, name)
  Object.defineProperty(globalThis, name, { configurable: true, value })
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, name, previous)
    else Reflect.deleteProperty(globalThis, name)
  })
}

test('entry paths are case-sensitive, independent of query and fragment, and never normalize invalid segments', () => {
  assert.equal(publicPath, prefix)
  assert.equal(entryPath, prefix + '/')
  for (const path of ['', '/sousarcv3', '/a/b.c_d~', '/apps/.well-known', '/api/v1']) {
    assert.equal(publicPathFromEntry(path + '/'), path)
    assert.equal(apiPath('/search?q=%2F..%2F', path), path + '/api/v1/search?q=%2F..%2F')
  }
  for (const invalid of [
    '/',
    'app',
    '//host',
    'https://other.test',
    '/a/',
    '/a//b',
    '/a/..',
    '/./b',
    '/%61',
    '/a/%2F',
    '/a\\b',
    '/a b',
    '/.well-known/arc',
    '/a?b',
    '/a#b',
  ]) {
    assert.throws(() => publicPathFromEntry(invalid + '/'), /entry path/, invalid)
    assert.throws(() => apiPath('/search', invalid), /API route/, invalid)
  }
  assert.throws(() => publicPathFromEntry('/apps/arc'), /entry path/)
  for (const route of ['https://other.test/api', '//host', '/\\other', '/a/../b', '/a/%2E.', '/%2e%2E/b', '/a#b']) {
    assert.throws(() => apiPath(route), /API route/, route)
  }
})

test('OAuth continuation requires the exact mounted authorize path and a non-empty query', async () => {
  const { oauthReturn } = await import('../src/auth/oauthReturn.ts')
  const search = (value: string) => '?' + new URLSearchParams({ oauth_return: value })
  const endpoint = prefix + '/oauth/authorize'
  const authorize = endpoint + '?state=x%23y&redirect_uri=https%3A%2F%2Fother.test%2F'
  assert.equal(oauthReturn(search(authorize)), authorize)
  assert.equal(oauthReturn(search(authorize) + '&oauth_return=' + encodeURIComponent(authorize)), null)
  for (const path of ['', '/apps/arc-3', '/apps/Arc-30', '/apps/%41rc-3', '/other/..' + prefix, prefix + prefix]) {
    assert.equal(oauthReturn(search(path + '/oauth/authorize?q=1')), null)
  }
  for (const value of [
    endpoint,
    endpoint + '?',
    endpoint + '/?a',
    origin + authorize,
    '/' + authorize,
    authorize + '#',
    authorize + '\n',
    authorize.replace('authorize', '%61uthorize'),
  ]) {
    assert.equal(oauthReturn(search(value)), null, value)
  }
})

test('shared links round trip here and remain external at other mounts on this origin', async t => {
  const { copyDocumentLink, parseLinkSource } = await import('../src/reader/linkService.ts')
  const { clearReadAddress, updateReadAddress } = await import('../src/reader/documentAddress.ts')
  const path = 'owner/workshop/book/page'
  const anchor = 'AAAAAAAAAAA'
  const suffix = '/?read=' + encodeURIComponent(path) + '#' + anchor
  const { url } = await copyDocumentLink(
    path.split('/').map(segment => ({ segment, entry: null })),
    anchor,
  )
  assert.equal(url, origin + prefix + suffix)
  assert.deepEqual(parseLinkSource(url, origin), { kind: 'address', path, anchor })
  for (const mount of [
    '',
    '/apps/Arc-30',
    '/apps/arc-3',
    '/other',
    prefix + '/nested',
    '/other/..' + prefix,
    prefix + '/%2e',
    prefix + '/nested/%2E%2E',
  ]) {
    const href = origin + mount + suffix
    assert.deepEqual(parseLinkSource(href, origin), { kind: 'external', href })
  }
  assert.equal(parseLinkSource(origin + prefix + '/?read=a&read=b', origin), null)
  const missingSlash = origin + prefix + '?read=x'
  assert.deepEqual(parseLinkSource(missingSlash, origin), { kind: 'external', href: missingSlash })
  const implicitRoot = origin + '?read=x'
  assert.deepEqual(parseLinkSource(implicitRoot, origin), { kind: 'external', href: implicitRoot })
  const replaced: URL[] = []
  install(t, 'history', { replaceState: (_: unknown, __: string, next: URL) => replaced.push(next) })
  updateReadAddress(path)
  clearReadAddress()
  assert.deepEqual(
    replaced.map(value => value.href),
    [url, origin + prefix + '/'],
  )
})

test('auth, injected reader and editor transports, images, transfer and export use the same API base', async t => {
  const { currentUser } = await import('../src/auth/api.ts')
  const { createReaderApi, readerRoutes } = await import('../src/reader/api.ts')
  const { createEditorApi } = await import('../src/editor/editorApi.ts')
  const { prepareDownload, previewUpload } = await import('../src/reader/transferApi.ts')
  const { exportDocuments } = await import('../src/reader/documentExport.ts')
  const { imageUrl } = await import('../src/images/types.ts')
  const { listImages, uploadImage } = await import('../src/images/imageLibraryApi.ts')
  const paths: string[] = []
  const injected: typeof fetch = async path => {
    paths.push(String(path))
    return new Response(null, { status: 204 })
  }
  t.mock.method(globalThis, 'fetch', async (path: string) => {
    paths.push(path)
    return path.endsWith('/document-exports') ? new Response(null, { status: 403 }) : Response.json({ images: [] })
  })
  install(
    t,
    'XMLHttpRequest',
    class {
      upload = {}
      status = 200
      response = { key: 'a/b' }
      onload!: () => void
      open(_method: string, path: string) {
        paths.push(path)
      }
      setRequestHeader() {}
      send() {
        this.onload()
      }
    },
  )
  await currentUser()
  await createReaderApi(async () => null, injected)('document', readerRoutes.document('a/b'), signal)
  const editor = createEditorApi(
    async () => null,
    async () => new Uint8Array(),
    injected,
  )
  await editor.findReceipt({ mode: 'update', key: 'a/b', payload: { request_id: 'x+y', base_revision: '1' } }, signal)
  await listImages('x+y', undefined, signal)
  const image = await uploadImage(
    'id',
    new File(['bytes'], 'photo.png'),
    { id: 'photo', display_name: 'photo', description: '' },
    signal,
    () => {},
  )
  assert.equal(imageUrl(image.key), prefix + '/api/v1/images/a%2Fb')
  await prepareDownload('id', false, signal)
  await previewUpload('a/b', { workshop_key: 'w', target_key: null, reflect_workshop_tags: true, decisions: [] }, signal)
  await assert.rejects(exportDocuments({ keys: ['k'], strict: true, resolution: 'source' }, signal), { status: 403 })
  assert.deepEqual(
    paths,
    [
      '/auth/me',
      '/documents/a%2Fb',
      '/documents/a%2Fb/edit-receipt?mode=update&request_id=x%2By',
      '/images?q=x%2By',
      '/images',
      '/document-downloads',
      '/document-uploads/a%2Fb/preview',
      '/document-exports',
    ].map(route => prefix + '/api/v1' + route),
  )
})

test('REST preview, REST requests and MCP all target this mount without cookies', async t => {
  const { externalApiRequest, verifyExternalApi } = await import('../src/auth/externalApi.ts')
  const { listMcpTools } = await import('../src/auth/mcpVerifier.ts')
  const requests: string[] = []
  t.mock.method(globalThis, 'fetch', async (path: string, options: RequestInit) => {
    assert.equal(options.credentials, 'omit')
    assert.equal(options.redirect, 'manual')
    requests.push(path)
    return Response.json({}, { status: 403 })
  })
  const input = { handle: 'a/b' }
  const preview = externalApiRequest('handle', input, true)
  assert.equal(preview.path, prefix + '/api/v1/external/handles/a%2Fb')
  await verifyExternalApi(externalApiRequest('handle', input), 'test', undefined, signal)
  await listMcpTools('test', signal)
  assert.deepEqual(requests, [preview.path, prefix + '/api/v1/mcp'])
})

test('both workers receive P separately from the search body and the fallback uses P once', async t => {
  const { BookSearchClient } = await import('../src/reader/bookSearch.ts')
  const { ReferenceClient } = await import('../src/references/client.ts')
  const book = '00000000-0000-0000-0000-000000000001'
  const jobs: (BookSearchRequest | ReferenceRequest)[] = []
  install(
    t,
    'Worker',
    class {
      onmessage!: (event: { data: object }) => void
      postMessage(job: BookSearchRequest | ReferenceRequest) {
        jobs.push(job)
        this.onmessage({ data: 'json' in job ? { fallback: true } : { id: job.id, status: 403 } })
      }
      terminate() {}
    },
  )
  const input = { book, query: 'topic' }
  t.mock.method(globalThis, 'fetch', async (path: string, options: RequestInit) => {
    assert.equal(path, prefix + '/api/v1/search')
    assert.deepEqual(JSON.parse(String(options.body)), input)
    return Response.json({ hits: [], incomplete: false })
  })
  const search = new BookSearchClient()
  t.after(() => search.dispose())
  await search.search(input, signal)
  const references = new ReferenceClient(book, {
    schema_version: 15,
    'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: 'Book' }, children: [] },
  })
  t.after(() => references.dispose())
  await new Promise<void>(resolve => {
    references.subscribe(null, { type: 'block_reference', key: 'r', ref: { kind: 'index', document: 'other' } }, true, () => resolve())
  })
  assert.deepEqual(
    jobs.map(job => job.publicPath),
    [prefix, prefix],
  )
})

test('flow, tabs, preferences and draft creation leave root storage untouched', async t => {
  const { storeAuthFlow, readAuthFlow } = await import('../src/auth/flow.ts')
  const { restoreTabs, saveTabs, forgetTabs } = await import('../src/reader/tabs.ts')
  const { collectionPreferenceKey } = await import('../src/reader/collectionSettings.ts')
  const { openDraftStore } = await import('../src/editor/draftStore.ts')
  const flow = { step: 'register-email', id: 'a'.repeat(43) } as const
  const original = new Map([
    ['sousarc.auth.flow', JSON.stringify(flow)],
    ['sousarc.reader.tabs.v1', 'legacy'],
    ['sousarc.reader.tabs.v2', 'root'],
    ['sousarc.editor.browser-tab', 'root-tab'],
  ])
  const values = new Map(original)
  const store = {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
    removeItem: (key: string) => values.delete(key),
  }
  install(t, 'localStorage', store)
  install(t, 'sessionStorage', store)
  assert.equal(readAuthFlow(), null)
  storeAuthFlow(flow)
  assert.deepEqual(readAuthFlow(), flow)
  storeAuthFlow(null)
  assert.equal(saveTabs('owner', restoreTabs('owner')), true)
  assert.ok(values.has(storageName('sousarc.reader.tabs.v2')))
  forgetTabs()
  assert.equal(collectionPreferenceKey('owner'), prefix + ':sousarc.reader.collection.v1:owner')
  assert.equal(storageName('sousarc-session'), prefix + ':sousarc-session')
  install(t, 'indexedDB', {
    open(name: string) {
      assert.equal(name, prefix + ':sousarc.editor.drafts')
      throw new Error('storage disabled')
    },
  })
  await assert.rejects(openDraftStore('owner'), /storage disabled/)
  assert.ok(values.delete(storageName('sousarc.editor.browser-tab')))
  assert.deepEqual(values, original)
})
