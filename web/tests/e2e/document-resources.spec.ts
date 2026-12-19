import { expect, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { isDeepStrictEqual } from 'node:util'
import { crc32, deflateSync } from 'node:zlib'
import type { AccountImage } from '../../src/images/types.ts'
import type { LibraryCommand, LibraryResult } from '../../src/reader/libraryApi.ts'
import type { EditableBody, SaveReceipt, TableNode, TextInlineNode } from '../../src/reader/types.ts'
import { book, createPath, editPath, wire } from './editor-library.ts'
import { json, type Pat, test } from './browsing-client.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

const key = (n: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, n]).toString('base64url')
const outer = key(3)
const inner = key(4)
const leaf = key(11)
const cellImage = key(16)
const external = '/api/v1/external'
const responseLimit = 8 * 1024 * 1024
const originalLimit = responseLimit / 4 * 3
const sizeHint = /vision.*REST.*separate authorization/i
const headers = (Origin: string) => ({ Origin, 'X-SousARC-CSRF': '1' })

// A translucent 2 × 2048 portrait, or a tiny opaque PNG with a private
// ancillary chunk to control the original size independently of compression.
function png(paddedSize?: number) {
  function chunk(type: string, data: Buffer) {
    const bytes = Buffer.alloc(data.length + 12)
    bytes.writeUInt32BE(data.length)
    bytes.write(type, 4)
    data.copy(bytes, 8)
    bytes.writeUInt32BE(crc32(bytes.subarray(4, -4)), bytes.length - 4)
    return bytes
  }
  const signature = Buffer.from('89504e470d0a1a0a', 'hex')
  const height = paddedSize ? 1 : 2048
  const header = Buffer.from('00000002000000000806000000', 'hex')
  header.writeUInt32BE(height, 4)
  const pixels = Buffer.alloc(height * 9, paddedSize ? 255 : 128)
  for (let i = 0; i < pixels.length; i += 9) pixels[i] = 0
  const parts = [signature, chunk('IHDR', header), chunk('IDAT', deflateSync(pixels)), chunk('IEND', Buffer.alloc(0))]
  if (paddedSize) {
    const size = parts.reduce((n, part) => n + part.length, 0)
    parts.splice(2, 0, chunk('saRc', Buffer.alloc(paddedSize - size - 12)))
  }
  return Buffer.concat(parts)
}

function documentBody(image_key: string): EditableBody {
  const image = (key: string, alt: string) => ({
    key, image_key, alt, element_description: alt + 'の説明', viewer_enabled: true,
  })
  const styled: TextInlineNode<true> = { type: 'text_color', key: key(8), color: '#3366cc', children: [
    { type: 'background_color', key: key(9), color: '#fff0aa', children: [
      { type: 'link', key: key(10), href: 'https://example.invalid/', children: [
        { type: 'ruby', key: key(12), reading: 'つきかげ', children: [
          { type: 'text', key: leaf, text: '月影' },
        ] },
      ] },
      { type: 'code', key: key(13), text: 'x<&y' },
    ] },
  ] }
  const table: TableNode<true> = {
    type: 'table',
    header: { metadata: { key: key(5) }, settings: { header_position: 'first_row' } },
    body: { rows: [
      { type: 'table_row', key: key(6), cols: [
        { type: 'table_cell', key: key(7), colspan: 2, children: [styled] },
        { type: 'dummy', count: 1 },
      ] },
      { type: 'table_row', key: key(14), cols: [
        { type: 'table_cell', key: key(15), children: [
          { type: 'text', key: key(17), text: '月影' },
          { type: 'inline_image', ...image(cellImage, 'セル図') },
        ] },
        { type: 'table_cell', key: key(18), children: [] },
      ] },
    ] },
  }
  return {
    schema_version: 9,
    'doc-root': {
      type: 'section', anchor: key(0), heading: { level: 1, title: '図録' }, children: [
        { type: 'image', ...image(key(1), '表紙') },
        { type: 'section', anchor: key(2), heading: { level: 2, title: '観察記録' }, children: [
          { type: 'collapse', key: outer, title: '夜空', default_close: false, children: [
            table,
            { type: 'collapse', key: inner, default_close: true, children: [
              { type: 'paragraph', key: key(19), children: [{ type: 'text', key: key(20), text: '内側の観測値' }] },
              { type: 'image', ...image(key(21), '拡大図') },
            ] },
          ] },
        ] },
      ],
    },
  }
}

async function save(page: Page, origin: string, body: EditableBody, previous?: SaveReceipt) {
  const bindings = await wire()
  const command = previous ? { base_revision: previous.revision } : { parent_key: book.key, title: '図録', id: null }
  const response = await page.request.post(origin + (previous ? editPath(previous.entry.key) : createPath), {
    headers: { ...headers(origin), 'Content-Type': 'application/msgpack' },
    data: Buffer.from(bindings.encode_write(previous ? 'update' : 'create', { ...command, body, request_id: randomUUID() })),
  })
  expect(response.status()).toBe(200)
  return bindings.decode('saveReceipt', await response.body()) as SaveReceipt
}

async function seed(page: Page, origin: string, paddedSize?: number) {
  const bytes = png(paddedSize)
  const upload = await page.request.post(origin + '/api/v1/images', {
    headers: headers(origin),
    multipart: {
      request_id: randomUUID(), id: 'portrait', display_name: '縦長', description: '',
      file: { name: 'portrait.png', mimeType: 'image/png', buffer: bytes },
    },
  })
  expect(upload.status()).toBe(201)
  const image = await upload.json() as AccountImage
  const body = documentBody(image.key)
  const saved = await save(page, origin, body)
  return { image, bytes, body, saved }
}

async function resolve(pat: Pat, saved: SaveReceipt) {
  const result = json<{ handle: string; revision: string }>(await pat.rest('POST', '/handles', { key: saved.entry.key }))
  expect(result.handle).toMatch(/^[A-Za-z0-9_-]{11}$/)
  expect(result.revision).toBe(saved.revision)
  return result.handle
}

type ImageRef = {
  node_handle: string; type: string; image_key: string; alt: string; element_description: string
  uri?: string; stored_uri?: string
}
type Annotated = {
  handle: string; revision: string; markdown: string; images: ImageRef[]
  styles: { node_handle: string; type: string; color: string; targets: string[] }[]
  collapses: { node_handle: string; title: string; default_close: boolean; omitted: boolean }[]
}
type Options = {
  version?: string; session_code?: string
  node?: string; heading_id?: string; images?: 'links' | 'none'
  expected_revision?: string; expand_collapses?: boolean
}
type AnnotationResult = {
  structuredContent: Omit<Annotated, 'markdown'>
  content: [{ type: 'text'; text: string }, ...{ type: 'resource_link'; uri: string }[]]
}

// Both projections must select the same leaves and insertions. Compare every
// field, accounting for the different URI schemes and MCP's single text block.
async function readBoth(pat: Pat, handle: string, { session_code, version, ...options }: Options = {}) {
  const section = Boolean(options.heading_id || session_code)
  const path = session_code ? '/sessions/' + encodeURIComponent(session_code) + '/current' : '/documents/' + handle
  const params = { format: 'annotated', ...options }
  const query = new URLSearchParams()
  for (const [k, v] of Object.entries(params)) query.set(k, String(v))
  if (options.node) query.set('part', 'node')
  const rest = json<Annotated>(await pat.rest('GET', path + (section ? '/section?' : '/export?') + query))
  const name = section ? 'get_section' : options.node ? 'get_node' : 'get_document'
  const args = { ...(session_code ? { session_code } : { handle }), ...params }
  const reply = await pat.rpc(name, args, version)
  const { result } = json<{ result: AnnotationResult }>(reply)
  const raw = JSON.stringify(rest) + reply.text
  expect(/"(blob|data)"\s*:/.test(raw), 'no inline bytes in annotated output').toBe(false)
  const { markdown, images, ...fields } = rest
  expect(Object.keys(rest).sort()).toEqual(['collapses', 'handle', 'images', 'markdown', 'revision', 'styles'])
  expect(rest.handle).toBe(handle)
  expect(rest.revision).toMatch(/^(0|[1-9]\d*)$/)
  const resources = images.map(({ uri, stored_uri, ...image }) => {
    if (uri === undefined && stored_uri === undefined) return image
    const suffix = '/images/' + image.node_handle
    const http = external + '/documents/' + handle + suffix + '?revision=' + rest.revision + '&variant='
    expect(uri).toBe(http + 'vision')
    expect(stored_uri).toBe(http + 'stored')
    const mcp = 'sousarc://documents/' + handle + '/revisions/' + rest.revision + suffix
    return { ...image, uri: mcp + '/vision', stored_uri: mcp + '/stored' }
  })
  expect(result.structuredContent).toEqual({ ...fields, images: resources })
  const [text, ...links] = result.content
  expect(text.type).toBe('text')
  expect(text.text.split(markdown).length).toBe(2)
  for (const style of fields.styles) {
    for (const value of [style.color, style.type, ...style.targets]) expect(text.text).toContain(value)
  }
  expect(links.map(link => [link.type, link.uri])).toEqual(
    result.structuredContent.images.filter(i => i.uri).map(i => ['resource_link', i.uri]),
  )
  return { rest, mcp: result.structuredContent, links, raw }
}

test('折りたたみを一段ずつ開き、結合表の装飾と画像を節・現在地・葉から読む', async ({ browse, library, page }) => {
  const { saved, image, body } = await seed(page, library.url)
  const pat = await browse.issue('annotated', { images: true, sessions: true })
  const handle = await resolve(pat, saved)
  const path = '/documents/' + handle
  const options = { images: 'links', expected_revision: saved.revision } as const
  const closed = await readBoth(pat, handle, options)
  const frame = { node_handle: outer, title: '夜空', default_close: false, omitted: true }
  const nested = { node_handle: inner, title: '詳細', default_close: true, omitted: true }
  expect(closed.rest.collapses).toEqual([frame])
  expect(closed.rest.markdown).toContain('〔折りたたみ ' + outer + '〕夜空')
  expect(closed.rest.styles).toEqual([])
  expect(closed.rest.images.map(i => i.alt)).toEqual(['表紙'])
  for (const hidden of [inner, '内側の観測値', '拡大図', cellImage, 'セル図', '月影', '#3366cc']) {
    expect(closed.raw.includes(hidden)).toBe(false)
  }

  const one = await readBoth(pat, handle, { ...options, node: closed.rest.collapses[0].node_handle })
  expect(one.rest.collapses).toEqual([{ ...frame, omitted: false }, nested])
  for (const hidden of ['表紙', '内側の観測値', '拡大図', key(21)]) expect(one.raw.includes(hidden)).toBe(false)
  expect(one.rest.images).toMatchObject([{
    node_handle: cellImage, image_key: image.key, type: 'inline_image', alt: 'セル図', element_description: 'セル図の説明',
  }])
  expect(one.links).toHaveLength(1)
  const styles = [
    { node_handle: key(8), type: 'text_color', color: '#3366cc', targets: [leaf, key(13)] },
    { node_handle: key(9), type: 'background_color', color: '#fff0aa', targets: [leaf, key(13)] },
  ]
  expect(one.rest.styles).toEqual(styles)
  expect(one.rest.markdown.match(/月影/g)).toHaveLength(2)
  expect(one.rest.markdown.match(/〔文字 /g)).toHaveLength(2)
  for (const visible of [
    '<th scope="col" colspan="2">', '<a href="https://example.invalid/"><ruby>', '<rt>つきかげ</rt>',
    '<code>x&lt;&amp;y</code>', '〔文字 ' + leaf + '〕', '〔画像 ' + cellImage + '〕', '<td></td>',
  ]) expect(one.rest.markdown).toContain(visible)
  const selected = await readBoth(pat, handle, { ...options, node: leaf })
  expect(selected.rest.styles).toEqual(styles.map(style => ({ ...style, targets: [leaf] })))
  expect(selected.rest.images).toEqual([])
  expect(selected.rest.collapses).toEqual([])

  const full = await readBoth(pat, handle, { ...options, expand_collapses: true })
  expect(full.rest.collapses).toEqual([frame, nested].map(c => ({ ...c, omitted: false })))
  expect(full.rest.markdown).toContain('内側の観測値')
  expect(full.rest.images.map(i => [i.node_handle, i.image_key, i.alt])).toEqual([
    [key(1), image.key, '表紙'], [cellImage, image.key, 'セル図'], [key(21), image.key, '拡大図'],
  ])
  expect(full.links).toHaveLength(3)
  const metadata = await readBoth(pat, handle)
  expect(metadata.rest.images).toEqual([{
    node_handle: key(1), type: 'image', image_key: image.key, alt: '表紙', element_description: '表紙の説明',
  }])
  const none = await readBoth(pat, handle, { node: inner, images: 'none' })
  expect(none.rest.images).toEqual([])
  expect(none.rest.markdown).toContain('拡大図の説明')
  expect(none.raw.includes(key(21))).toBe(false)

  const index = json<{ items: { heading_id: string; title: string }[] }>(await pat.rest('GET', path + '/index'))
  expect(index.items.map(i => i.title)).toEqual(['図録', '観察記録'])
  const { heading_id } = index.items[1]
  const expanded = { ...options, expand_collapses: true }
  const section = await readBoth(pat, handle, { ...expanded, heading_id })
  expect(section.raw.includes('表紙')).toBe(false)
  expect(section.rest.images).toEqual(full.rest.images.slice(1))
  const { session_code } = json<{ session_code: string }>(await pat.rest('POST', '/sessions', {}), [201])
  const cursor = '/sessions/' + encodeURIComponent(session_code) + '/cursor'
  expect((await pat.rest('PATCH', cursor, { action: 'open', handle, heading_id, base_revision: 0 })).status).toBe(200)
  const focused = await readBoth(pat, handle, { ...expanded, session_code })
  expect(isDeepStrictEqual(focused.rest, section.rest)).toBe(true)

  const legacy = await pat.rest('GET', path + '/export')
  expect(legacy.mediaType).toBe('text/markdown')
  expect(legacy.text).toContain('内側の観測値')
  expect((await pat.tool('get_document', { handle })).content).toEqual([{ type: 'text', text: legacy.text }])
  const ssdf = await pat.rest('GET', path + '/ssdf')
  expect(ssdf.mediaType).toBe('application/msgpack')
  expect(JSON.stringify((await wire()).decode('document', ssdf.body)).includes('内側の観測値')).toBe(true)
  expect(json<{ body: EditableBody }>(await pat.rest('GET', path + '/export?format=json')).body).toEqual(body)
  const subtree = json(await pat.rest('GET', path + '/nodes/' + inner))
  expect(subtree).toMatchObject({ type: 'collapse', key: inner, default_close: true })
  expect((await pat.tool('get_node', { handle, node: inner, format: 'json' })).structuredContent).toEqual(subtree)
  const search = { query: '内側の観測値', methods: { exact: 1 }, fields: ['body'] }
  const hits = json<{ hits: { document_handle: string }[] }>(await pat.rest('QUERY', '/search', search))
  expect(hits.hits.map(hit => hit.document_handle)).toContain(handle)
  expect((await pat.tool('search', search)).structuredContent).toEqual(hits)
})

type Resource = { uri: string; mimeType: string; blob: string }
type Asset = { type: string; mimeType: string; data: string }
type Failure = { error: { code: number; message: string } }
type ToolFailure = { result: { isError: boolean; content: { type: string; text: string }[] } }

function rpc(pat: Pat, method: string, params: object, version?: string) {
  return pat.mcp({ jsonrpc: '2.0', id: method, method, params }, version)
}

async function initialize(pat: Pat, version: string, enabled: boolean) {
  const init = await rpc(pat, 'initialize', {
    protocolVersion: version, capabilities: {}, clientInfo: { name: 'document-resources', version: '1' },
  })
  const { result } = json<{ result: { protocolVersion: string; capabilities: { resources?: object } } }>(init)
  expect(result.protocolVersion).toBe(version)
  expect(result.capabilities.resources).toEqual(enabled ? {} : undefined)
  const ready = await pat.mcp({ jsonrpc: '2.0', method: 'notifications/initialized' }, version)
  expect(ready.status).toBe(202)
  const tools = json<{ result: { tools: { name: string }[] } }>(await rpc(pat, 'tools/list', {}, version))
  expect(tools.result.tools.some(t => t.name === 'asset_get')).toBe(enabled)
  const listing = await rpc(pat, 'resources/list', {}, version)
  if (enabled) expect(json(listing)).toEqual({ jsonrpc: '2.0', id: 'resources/list', result: { resources: [] } })
  else expect(json<Failure>(listing).error.code).toBe(-32601)
}

async function download(pat: Pat, uri: string, mime: string) {
  const reply = await pat.rest('GET', uri.slice(external.length))
  expect(reply.status).toBe(200)
  expect(reply.mediaType).toBe(mime)
  expect(reply.cacheControl).toContain('no-store')
  expect(reply.contentTypeOptions).toBe('nosniff')
  expect(reply.contentLength).toBe(String(reply.body.length))
  return reply.body
}

// Never include a blob, a data field or the complete RPC response in a diff.
async function checkBytes(pat: Pat, version: string, image: ImageRef, variant: 'vision' | 'stored', bytes: Buffer, mime: string) {
  const uri = variant === 'vision' ? image.uri! : image.stored_uri!
  const read = await rpc(pat, 'resources/read', { uri }, version)
  const { contents } = json<{ result: { contents: Resource[] } }>(read).result
  expect(contents.length).toBe(1)
  expect(contents[0].uri).toBe(uri)
  expect(contents[0].mimeType).toBe(mime)
  expect(Buffer.from(contents[0].blob, 'base64').equals(bytes), 'resources/read bytes').toBe(true)

  // The tool selects vision by default even if the input URI names the original.
  const args = variant === 'vision' ? { uri: image.stored_uri } : { uri: image.uri, variant }
  const tool = await pat.rpc('asset_get', args, version)
  const { content } = json<{ result: { content: Asset[] } }>(tool).result
  expect(content.length).toBe(1)
  expect(content[0].type).toBe('image')
  expect(content[0].mimeType).toBe(mime)
  expect(Buffer.from(content[0].data, 'base64').equals(bytes), 'asset_get bytes').toBe(true)
  expect(tool.text.split(content[0].data).length).toBe(2)
}

test('両MCP版で画像権限を明示したPATだけが原本と縮小版を取得できる', async ({ browse, library, page }) => {
  const reader = await browse.issue('reader')
  const pat = await browse.issue('images', { images: true })
  const { saved, bytes } = await seed(page, library.url)
  const handle = await resolve(pat, saved)
  const denied = await page.request.post(library.url + '/api/v1/auth/api-tokens', {
    headers: headers(library.url),
    data: { name: 'write-only', target: { kind: 'book', key: book.key }, read: false, write: true, images: true },
  })
  expect(denied.status()).toBe(400)
  for (const version of ['2025-11-25', '2025-06-18']) {
    await test.step(version, async () => {
      await initialize(reader, version, false)
      await initialize(pat, version, true)
      const options = { node: outer, images: 'links', version } as const
      const { rest, mcp, links } = await readBoth(pat, handle, options)
      expect(links).toHaveLength(1)
      const uri = links[0].uri
      const limited = await readBoth(reader, handle, options)
      expect(limited.rest.images[0].alt).toBe('セル図')
      expect(limited.links).toHaveLength(0)
      expect(limited.raw.includes('sousarc://')).toBe(false)
      for (const url of [rest.images[0].uri!, rest.images[0].stored_uri!]) {
        expect((await reader.rest('GET', url.slice(external.length))).status).toBe(404)
      }
      expect(json<Failure>(await rpc(reader, 'resources/read', { uri }, version)).error.code).toBe(-32601)
      expect(json<Failure>(await reader.rpc('asset_get', { uri }, version)).error.code).toBe(-32602)
      const stored = await download(pat, rest.images[0].stored_uri!, 'image/png')
      expect(stored.equals(bytes)).toBe(true)
      const vision = await download(pat, rest.images[0].uri!, 'image/png')
      expect(vision.length).toBeLessThanOrEqual(2 * 1024 * 1024)
      expect(vision.readUInt32BE(16)).toBeLessThanOrEqual(2)
      expect(vision.readUInt32BE(20)).toBe(1536)
      await checkBytes(pat, version, mcp.images[0], 'vision', vision, 'image/png')
      await checkBytes(pat, version, mcp.images[0], 'stored', stored, 'image/png')
    })
  }
})

async function expectToolFailure(reply: ReturnType<Pat['rpc']>, hint: RegExp) {
  const { result } = json<ToolFailure>(await reply)
  expect(result.isError).toBe(true)
  expect(result.content.length).toBe(1)
  expect(result.content[0].type).toBe('text')
  expect(hint.test(result.content[0].text), 'tool error should include ' + hint).toBe(true)
}

async function expectUnavailable(pat: Pat, path: string, uri: string, status: 404 | 409) {
  expect((await pat.rest('GET', path)).status).toBe(status)
  const { error } = json<Failure>(await rpc(pat, 'resources/read', { uri }))
  expect(error.code).toBe(status === 404 ? -32002 : -32001)
  await expectToolFailure(pat.rpc('asset_get', { uri }), status === 404 ? /404/ : /Reload/)
}

async function libraryCommand(page: Page, origin: string, command: LibraryCommand) {
  const bindings = await wire()
  const reply = await page.request.post(origin + '/api/v1/library/command', {
    headers: { ...headers(origin), 'Content-Type': 'application/msgpack' },
    data: Buffer.from(bindings.encode_write('library', command)),
  })
  expect(reply.status(), command.action).toBe(200)
  return bindings.decode('libraryResult', await reply.body()) as LibraryResult
}

test('委任対象のBookを削除すると既存の画像リンクからは取得できない', async ({ browse, library, page }) => {
  const { saved } = await seed(page, library.url)
  const pat = await browse.issue('removed-book', { images: true })
  const { rest, links } = await readBoth(pat, await resolve(pat, saved), { images: 'links' })
  const path = rest.images[0].uri!.slice(external.length)
  expect((await pat.rest('GET', path)).status).toBe(200)
  const { revision } = await libraryCommand(page, library.url, { action: 'check_delete', key: book.key })
  await libraryCommand(page, library.url, { action: 'delete', key: book.key, revision, request_id: randomUUID() })
  await expectUnavailable(pat, path, links[0].uri, 404)
})

test('リンクの使用時にBook・版・挿入位置・削除・PAT失効を再検査する', async ({ browse, library, page }) => {
  const { saved, body, image } = await seed(page, library.url)
  const pat = await browse.issue('recheck', { images: true })
  const handle = await resolve(pat, saved)
  const base = '/documents/' + handle
  const options = { images: 'links', expand_collapses: true } as const
  const before = await readBoth(pat, handle, options)
  const path = before.rest.images[0].uri!.slice(external.length)
  const uri = before.links[0].uri
  expect((await pat.rest('GET', path)).status).toBe(200)
  expect((await pat.rest('GET', path.split('?')[0])).status).toBe(400)
  expect(json<Failure>(await rpc(pat, 'resources/read', { uri: uri + '?variant=stored' })).error.code).toBe(-32602)
  await expectUnavailable(pat, path.replace(key(1), leaf), uri.replace(key(1), leaf), 404)
  for (const args of [
    { format: 'annotated', part: 'metadata' },
    { format: 'annotated', expected_revision: '01' },
    { format: 'markdown', images: 'links' },
  ]) {
    const query = new URLSearchParams(Object.entries(args))
    expect((await pat.rest('GET', base + '/export?' + query)).status).toBe(400)
    expect(json<Failure>(await pat.rpc('get_document', { handle, ...args })).error.code).toBe(-32602)
  }

  const other = await libraryCommand(page, library.url, {
    action: 'create_book', workshop_key: saved.entry.workshop!, title: '別の本', id: 'other', request_id: randomUUID(),
  })
  const outside = await browse.issue('other', { images: true, bookKey: other.entry!.key })
  await expectUnavailable(outside, path, uri, 404)

  // Remove the cover only. Two references to the very same asset survive.
  body['doc-root'].children.shift()
  const updated = await save(page, library.url, body, saved)
  expect(updated.revision).not.toBe(saved.revision)
  const stale = base + '/export?format=annotated&expected_revision=' + saved.revision
  expect(json(await pat.rest('GET', stale), [409])).toMatchObject({ error: 'revision_conflict' })
  await expectToolFailure(pat.rpc('get_document', {
    handle, format: 'annotated', expected_revision: saved.revision,
  }), /Reload/)
  await expectUnavailable(pat, path, uri, 409)
  await expectUnavailable(outside, path, uri, 404)
  expect((await outside.rest('GET', stale)).status).toBe(404)
  await expectUnavailable(pat,
    path.replace('revision=' + saved.revision, 'revision=' + updated.revision),
    uri.replace('/revisions/' + saved.revision, '/revisions/' + updated.revision), 404,
  )
  const current = await readBoth(pat, handle, { ...options, expected_revision: updated.revision })
  expect(current.links).toHaveLength(2)
  const stored = current.rest.images[0].stored_uri!.slice(external.length)
  const resource = current.mcp.images[0].stored_uri!
  expect((await pat.rest('GET', stored)).status).toBe(200)
  const revoked = await browse.issue('revoked', { images: true })
  expect((await revoked.rest('GET', stored)).status).toBe(200)
  expect((await revoked.revoke()).status).toBe(204)
  expect((await revoked.rest('GET', stored)).status).toBe(401)
  expect((await rpc(revoked, 'resources/read', { uri: resource })).status).toBe(401)
  expect((await revoked.rpc('asset_get', { uri: resource })).status).toBe(401)

  const removed = await page.request.post(library.url + '/api/v1/images/' + image.key + '/delete', {
    headers: headers(library.url), data: { revision: image.revision },
  })
  expect(removed.status()).toBe(204)
  await expectUnavailable(pat, stored, resource, 404)
  const deleted = await readBoth(pat, handle, { ...options, expected_revision: updated.revision })
  expect(deleted.links).toHaveLength(0)
  expect(deleted.rest.images.map(i => i.alt)).toEqual(['セル図', '拡大図'])
  expect(deleted.rest.markdown).toContain('セル図')
})

test('原本がMCPの上限を超えたときは縮小版と別認可のRESTを案内する', async ({ browse, page, library }) => {
  const { saved, bytes } = await seed(page, library.url, originalLimit)
  const pat = await browse.issue('large', { images: true })
  const handle = await resolve(pat, saved)
  const version = '2025-11-25'
  await initialize(pat, version, true)
  const { rest, mcp } = await readBoth(pat, handle, { images: 'links', version })
  const stored = await download(pat, rest.images[0].stored_uri!, 'image/png')
  expect(stored.equals(bytes)).toBe(true)
  const uri = mcp.images[0].stored_uri!
  const { error } = json<Failure>(await rpc(pat, 'resources/read', { uri }, version))
  expect(error.code).toBe(-32603)
  expect(sizeHint.test(error.message)).toBe(true)
  await expectToolFailure(pat.rpc('asset_get', { uri, variant: 'stored' }, version), sizeHint)
  const vision = await download(pat, rest.images[0].uri!, 'image/jpeg')
  expect(vision.length).toBeLessThanOrEqual(2 * 1024 * 1024)
  await checkBytes(pat, version, mcp.images[0], 'vision', vision, 'image/jpeg')
})

test('JSON-RPCのIDを含めて8 MiBちょうどの原本応答と1バイトの超過を区別する', async ({ browse, page, library }) => {
  const { saved, bytes } = await seed(page, library.url, originalLimit - 4096)
  const pat = await browse.issue('boundary', { images: true })
  const handle = await resolve(pat, saved)
  const version = '2025-06-18'
  await initialize(pat, version, true)
  const { mcp } = await readBoth(pat, handle, { images: 'links', version })
  const uri = mcp.images[0].stored_uri!
  const read = (id: string) => pat.mcp({ jsonrpc: '2.0', id, method: 'resources/read', params: { uri } }, version)

  // Measure the actual envelope so this test does not depend on the lengths
  // of server-assigned identifiers or on JSON field ordering.
  const base = await read('x')
  expect(base.body.length).toBeGreaterThan(responseLimit - 8192)
  const id = 'x'.repeat(1 + responseLimit - base.body.length)
  const exact = await read(id)
  expect(exact.body.length).toBe(responseLimit)
  const received = json<{ id: string; result: { contents: Resource[] } }>(exact)
  expect(received.id === id).toBe(true)
  expect(Buffer.from(received.result.contents[0].blob, 'base64').equals(bytes)).toBe(true)
  const over = json<Failure & { id: string }>(await read(id + 'x'))
  expect(over.id === id + 'x').toBe(true)
  expect(over.error.code).toBe(-32603)
  expect(sizeHint.test(over.error.message)).toBe(true)
})
