import { expect, type APIResponse } from '@playwright/test'
import { imageNodeKey, seedImageDocument } from './document-resource-fixture.ts'
import { book, money, owner, test } from './editor-library.ts'

// The mount can itself contain the API prefix. Strip exactly one copy.
const publicPath = '/api/v1/external'
test.use({ publicPath, trace: 'off', screenshot: 'off', video: 'off' })

async function json(response: APIResponse, status = 200) {
  expect(response.status()).toBe(status)
  return response.json()
}

test('複数階層でもダウンロードの HEAD では文書を消費しない', async ({ library, page, request }) => {
  const collection = library.base + '/api/v1/document-downloads'
  const ticket = await json(await page.request.post(collection, {
    headers: { Origin: library.url, 'X-SousARC-CSRF': '1' },
    data: { key: money.key, format: 'ssdf' },
  }))
  const url = collection + '/' + ticket.id
  expect((await request.head(url)).status()).toBe(401)
  const head = await page.request.head(url)
  expect(head.status()).toBe(200)
  expect(await head.body()).toHaveLength(0)
  const response = await page.request.get(url)
  expect(response.status()).toBe(200)
  expect(head.headers()['content-disposition']).toContain('.sarcpage')
  expect(head.headers()['content-disposition']).toBe(response.headers()['content-disposition'])
  expect(Number(head.headers()['content-length'])).toBe((await response.body()).length)
  expect((await page.request.get(url)).status()).toBe(404)
})

test('指定パスで同じ文書と画像を REST と MCP から取得し、公開 Host と Origin を照合する', async ({ library, page, request }) => {
  const { base, url: origin } = library
  const { image, bytes, saved: { entry, revision } } = await seedImageDocument(page, base)
  const head = await page.request.head(base + '/api/v1/images/' + image.key)
  expect(head.status()).toBe(200)
  expect(Number(head.headers()['content-length'])).toBe(bytes.length)
  const admin = { Origin: origin, 'X-SousARC-CSRF': '1' }
  const { token } = await json(await page.request.post(base + '/api/v1/auth/api-tokens', {
    headers: admin,
    data: { name: 'mounted-images', target: { kind: 'book', key: book.key }, read: true, write: false, images: true, sessions: true },
  }), 201)
  const headers = { Origin: origin, Authorization: 'Bearer ' + token }
  const external = '/api/v1/external'
  const resolve = (url: string) => request.post(base + external + '/handles', { headers, data: { url } })
  const mcp = (method: string, params: object, override: Record<string, string> = {}) =>
    request.post(base + '/api/v1/mcp', {
      headers: { ...headers, Accept: 'application/json, text/event-stream', ...override },
      data: { jsonrpc: '2.0', id: 1, method, params }, maxRedirects: 0,
    })
  const call = async (name: string, args: object) =>
    (await json(await mcp('tools/call', { name, arguments: args }))).result

  const query = new URLSearchParams({ read: `${owner}/sousarc/${book.id}/@${entry.key}` })
  const reader = base + '/?' + query
  const { handle, key } = await json(await resolve(reader))
  expect(key).toBe(entry.key)
  expect(handle).toMatch(/^[A-Za-z0-9_-]{11}$/)
  for (const url of [reader, 'sarcdoc:' + key]) {
    expect((await call('resolve_document', { url })).structuredContent).toMatchObject({ handle, key, revision })
  }
  for (const url of [origin + '/?' + query, reader + '&' + query, reader + '#' + imageNodeKey(0)]) {
    expect((await resolve(url)).status()).toBe(400)
    const rejected = await call('resolve_document', { url })
    expect(rejected.isError).toBe(true)
    expect(rejected.content[0].text).toContain('HTTP 400')
  }

  const path = external + '/documents/' + handle
  const params = { format: 'annotated', images: 'links' }
  const rest = await json(await request.get(base + path + '/export', { headers, params }))
  const mcpDocument = await call('get_document', { handle, ...params })
  expect(rest.markdown).toContain('表紙')
  expect(mcpDocument.content[0].text).toContain(rest.markdown)
  const node = imageNodeKey(1)
  for (const [field, variant] of [['uri', 'vision'], ['stored_uri', 'stored']]) {
    const uri = rest.images[0][field]
    expect(uri).toBe(`${publicPath}${path}/images/${node}?revision=${revision}&variant=${variant}`)
    // Follow the returned path verbatim without adding or stripping the mount.
    const response = await request.get(origin + uri, { headers, maxRedirects: 0 })
    expect(response.status()).toBe(200)
    expect(response.headers()['content-type']).toBe('image/png')
    const image = await response.body()
    if (variant === 'stored') expect(image.equals(bytes)).toBe(true)
    else expect(image.readUInt32BE(20)).toBe(1536)

    const resource = mcpDocument.structuredContent.images[0][field]
    expect(resource).toBe(`sousarc://documents/${handle}/revisions/${revision}/images/${node}/${variant}`)
    const { result } = await json(await mcp('resources/read', { uri: resource }))
    const [content] = result.contents
    expect(content.uri).toBe(resource)
    expect(content.mimeType).toBe('image/png')
    expect(Buffer.from(content.blob, 'base64').equals(image)).toBe(true)
  }

  const sessions = base + external + '/sessions'
  const { session_code } = await json(await request.post(sessions, { headers, data: {} }), 201)
  const session = sessions + '/' + encodeURIComponent(session_code)
  const opened = await json(await request.patch(session + '/cursor', {
    headers, data: { action: 'open', url: reader, base_revision: 0 },
  }))
  expect(opened.current).toMatchObject({ handle, key })
  const current = await call('get_document', { session_code, ...params })
  expect(current.structuredContent.images).toEqual(mcpDocument.structuredContent.images)
  expect((await request.delete(session, { headers })).status()).toBe(204)

  // Resume a REST cursor through MCP, where the same public base must be used.
  const parent = (await call('resolve_document', { key: book.key })).structuredContent.handle
  const children = { relation: 'children', limit: 2 }
  const first = await json(await request.get(base + external + '/documents/' + parent + '/relations', { headers, params: children }))
  expect(first.next_cursor).toEqual(expect.any(String))
  const next = await call('list_document_relations', { handle: parent, ...children, cursor: first.next_cursor })
  expect(next.structuredContent.items).toMatchObject([{ handle }])

  const { hostname, port } = new URL(origin)
  const invalidHeaders: Record<string, string>[] = [
    { Origin: base }, { Origin: 'https://other.invalid' }, { Host: hostname }, { Host: 'other.invalid:' + port },
  ]
  for (const override of invalidHeaders) {
    expect((await mcp('ping', {}, override)).status(), JSON.stringify(override)).toBe(403)
  }

  // Legacy delegated search takes a separate proxy route through Content.
  const delegation = await page.request.post(base + '/api/v1/search/delegations', { headers: admin, data: { book: book.key } })
  expect(delegation.ok()).toBe(true)
  const search = await mcp('tools/call', {
    name: 'search', arguments: { query: entry.title, fields: ['title'], methods: { exact: 1 }, preprocess: 'identity' },
  }, { Authorization: 'Bearer ' + (await delegation.json()).token })
  expect((await json(search)).result.structuredContent.hits).toMatchObject([{ entry: { key } }])
})
