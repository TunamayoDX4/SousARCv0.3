import { expect, type APIRequestContext, type APIResponse, type Page } from '@playwright/test'
import { execFile } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'
import type { LibraryCommand, LibraryResult } from '../../src/reader/libraryApi.ts'
import type { DocumentDescriptions, DocumentHeader, EditableBody, Entry, Hit, SaveReceipt, TableCell } from '../../src/reader/types.ts'
import { account, button, chooseAccountAction, heading, userMenuButton, userOptions } from './auth-helpers.ts'
import { book, life, money, owner, read, snapshot, test as libraryTest, wire } from './editor-library.ts'
import { bodyFunctionFixture, displayNumber, expression, replaceBody, seedDirectInputs, seedLinkedInputs, seedReferences, seedTableImport, sourceText } from './reference-library.ts'

const api = '/api/v1'
const external = api + '/external'
const tokens = api + '/auth/api-tokens'
const mcp = api + '/mcp'
const nodeKey = /^[A-Za-z0-9_-]{11}$/
const cellText = '受け取るもの'
const cellSearch = { query: cellText, fields: ['body'], methods: { exact: 1 }, preprocess: 'identity' }
const bookTarget = { kind: 'book', key: book.key } as const
const mutationHeaders = (origin: string) => ({ Origin: origin, 'X-SousARC-CSRF': '1' })
const bearer = (token: string) => ({ Authorization: 'Bearer ' + token })
const documentPath = (handle: string) => external + '/documents/' + encodeURIComponent(handle)
const handlePath = (handle: string) => external + '/handles/' + encodeURIComponent(handle)
const relationPath = (handle: string) => documentPath(handle) + '/relations'
const nodePath = (path: string, key: string) => path + '/nodes/' + encodeURIComponent(key)

type Handle = { handle: string; key: string; revision: string; expires_at: number }
type Target = { kind: 'book' | 'workshop'; key: string }
type IssuedToken = { id: string; token: string; expires_at: unknown }
type Metadata = DocumentHeader & { revision: string }
type DocumentExport = { metadata: Metadata; body: EditableBody | null }
type NodeList = { nodes: { node_handle: string; type: string; parent: string | null; heading?: string }[] }
type SearchResult = {
  hits: (Hit & { document_handle: string; reference_key?: string })[]
  node_hits: { document_key: string; document_handle: string; node_handle: string; field: string; snippet: string; score: number }[]
  incomplete: boolean
}

const test = libraryTest.extend<{ client: APIRequestContext }>({
  client: async ({ library, playwright }, use) => {
    const client = await playwright.request.newContext({ baseURL: library.url, ignoreHTTPSErrors: true })
    try {
      await use(client)
    } finally {
      await client.dispose()
    }
  },
})

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

test('OAuthの公開メタデータと認可開始を配信サーバー経由で取得する', async ({ library, client }) => {
  const issuer = library.url
  const metadata = await json(await client.get('/.well-known/oauth-authorization-server'))
  expect(metadata).toMatchObject({
    issuer, authorization_endpoint: issuer + '/oauth/authorize', token_endpoint: issuer + '/oauth/token',
    client_id_metadata_document_supported: true, code_challenge_methods_supported: ['S256'],
    scopes_supported: ['documents:read', 'documents:write', 'images:read', 'documents:batch-read'],
  })
  for (const resource of [external, mcp]) {
    const discovery = '/.well-known/oauth-protected-resource' + resource
    expect(await json(await client.get(discovery))).toMatchObject({
      resource: issuer + resource, authorization_servers: [issuer], bearer_methods_supported: ['header'],
      scopes_supported: resource === mcp ? ['documents:read', 'images:read', 'documents:batch-read'] : ['documents:read', 'documents:write', 'images:read', 'documents:batch-read'],
    })
    const path = resource === external ? external + '/search' : mcp
    const method = resource === external ? 'QUERY' : 'POST'
    const response = await client.fetch(path, { method, data: {} })
    expectStatus(response, 401)
    expect(response.headers()['www-authenticate']).toContain(issuer + discovery)
    for (const origin of ['null', 'https://unrelated.example']) {
      const rejected = await client.fetch(path, { method, data: {}, headers: { Origin: origin } })
      expect(await json(rejected, 403)).toEqual({ error: 'invalid_origin' })
      expect(rejected.headers()['www-authenticate']).toBeUndefined()
    }
  }
  const start = await client.get('/oauth/authorize', { params: {
    client_id: 'https://client.example.org/sousarc.json', redirect_uri: 'https://client.example.org/callback',
    response_type: 'code', scope: 'documents:read', resource: issuer + mcp,
    code_challenge: 'A'.repeat(43), code_challenge_method: 'S256', state: 'browser-fixture',
  } })
  expectStatus(start, 200)
  expect(start.headers()['content-security-policy']).toContain("default-src 'none'")
  expect(start.headers()['cache-control']).toContain('no-store')
  expect(await start.text()).toContain('oauth_return=')
})

test('詳細検索は各ブラウザからJSON付きQUERYを受け、POSTを拒否する', async ({ page, library, client, playwright }) => {
  const path = external + '/search'
  const options = await client.fetch(path, { method: 'OPTIONS' })
  expectStatus(options, 204)
  expect(options.headers()).toMatchObject({ allow: 'QUERY, OPTIONS', 'accept-query': 'application/json' })
  for (const [url, allow] of [[path, 'QUERY, OPTIONS'], [api + '/search', 'GET, HEAD, QUERY, OPTIONS']]) {
    const old = await client.post(url, { data: cellSearch })
    expectStatus(old, 405)
    expect(old.headers().allow).toBe(allow)
  }
  const session = await page.context().storageState()
  const pat = await issue(page, library.url, 'browser-search', bookTarget)
  for (const engine of [playwright.chromium, playwright.firefox, playwright.webkit]) {
    await test.step(engine.name(), async () => {
      const browser = await engine.launch()
      try {
        const tab = await browser.newPage({ ignoreHTTPSErrors: true, storageState: session })
        await tab.goto(library.url)
        const results = await tab.evaluate(async ({ path, token, input }) => {
          const send = (url: string, headers: Record<string, string>) => fetch(url, {
            method: 'QUERY', headers: { 'Content-Type': 'application/json', ...headers },
            mode: 'cors', body: JSON.stringify(input),
          })
          const scoped = await send(path, { Authorization: 'Bearer ' + token })
          const cookie = await send('/api/v1/search', { 'X-SousARC-CSRF': '1' })
          const missingCsrf = await send('/api/v1/search', {})
          return {
            statuses: [scoped.status, cookie.status, missingCsrf.status], cache: scoped.headers.get('cache-control'),
            scoped: (await scoped.json()).node_hits?.length, cookie: (await cookie.json()).hits?.length,
          }
        }, { path, token: pat.token, input: { ...cellSearch, book: book.key } })
        expect(results.statuses).toEqual([200, 200, 403])
        expect(results.cache).toBe('no-store')
        expect(results.scoped).toBeGreaterThan(0)
        expect(results.cookie).toBeGreaterThan(0)
      } finally {
        await browser.close()
      }
    })
  }
})

test('書き込み専用の対象解決と公開HTTPS検証CLI', async ({ page, library, client }) => {
  const writeOnly = await json<IssuedToken>(await page.request.post(library.url + tokens, {
    headers: mutationHeaders(library.url), data: { name: 'write-only', target: bookTarget, read: false, write: true },
  }), 201)
  const headers = bearer(writeOnly.token)
  const parent = await resolve(client, headers, { key: book.key })
  expectStatus(await client.get(documentPath(parent.handle) + '/metadata', { headers }), 403)
  expectStatus(await client.get(handlePath(parent.handle), { headers }), 403)
  expectStatus(await client.get(relationPath(parent.handle), { headers, params: { relation: 'hierarchy' } }), 403)
  expectStatus(await client.fetch(external + '/search', { method: 'QUERY', headers, data: cellSearch }), 403)
  const mcpDenied = await client.post(mcp, { headers, data: {} })
  expect(await json(mcpDenied, 403)).toEqual({ error: 'forbidden' })
  expect(mcpDenied.headers()['www-authenticate']).toContain('error="insufficient_scope"')
  const updated = await json<SaveReceipt>(await client.patch(documentPath(parent.handle), {
    headers, data: { request_id: randomUUID(), base_revision: parent.revision, title: '書き込み専用で更新したBook' },
  }))
  expect(updated.entry.key).toBe(book.key)
  expect(updated.revision).not.toBe(parent.revision)

  const pat = await issue(page, library.url, 'cli-verification', bookTarget, true)
  const { stdout } = await promisify(execFile)('cargo', [
    'xtask', 'verify-external-api', '--origin', library.url, '--ca-cert', library.publicCa,
    '--query', cellText, '--parent-handle', parent.handle,
  ], {
    cwd: fileURLToPath(new URL('../../../', import.meta.url)),
    env: { ...process.env, SOUSARC_EXTERNAL_API_TOKEN: pat.token },
  })
  expect(stdout).toContain('Public external API verification passed')
  expect(stdout.includes(pat.token)).toBe(false)
})

function expectStatus(response: APIResponse, status: number) {
  const url = new URL(response.url())
  expect(response.status(), url.pathname + url.search).toBe(status)
}

async function json<T>(response: APIResponse, status = 200): Promise<T> {
  expectStatus(response, status)
  expect(response.headers()['content-type']).toContain('application/json')
  return response.json()
}

async function issue(page: Page, origin: string, name: string, target: Target, write = false) {
  const data = { name, target, read: true, write }
  const response = await page.request.post(origin + tokens, { headers: mutationHeaders(origin), data })
  const issued = await json<IssuedToken>(response, 201)
  expect(Boolean(issued.id && issued.token && issued.expires_at)).toBe(true)
  return issued
}

async function resolve(client: APIRequestContext, headers: Record<string, string>, locator: object) {
  const result = await json<Handle>(await client.post(external + '/handles', { headers, data: locator }))
  expect(result.handle).toBeTruthy()
  expect(result.revision).toBeTruthy()
  expect(result.expires_at).toBeTruthy()
  return result
}

async function createLibraryEntry(page: Page, origin: string, command: Extract<LibraryCommand, { action: 'create_book' | 'create_tag' }>) {
  const bindings = await wire()
  const response = await page.request.post(origin + api + '/library/command', {
    headers: { ...mutationHeaders(origin), 'Content-Type': 'application/msgpack' },
    data: Buffer.from(bindings.encode_write('library', command)),
  })
  expectStatus(response, 200)
  const result = bindings.decode('libraryResult', await response.body()) as LibraryResult
  expect(result.entry).toMatchObject({ kind: command.action === 'create_book' ? 'book' : 'tag', title: command.title })
  return result.entry!
}

async function createEmptyBook(page: Page, origin: string, workshop: string) {
  const entry = await createLibraryEntry(page, origin, {
    action: 'create_book', workshop_key: workshop, title: '別の本', id: 'external-api-other', request_id: randomUUID(),
  })
  return entry.key
}

async function searchCell(client: APIRequestContext, headers: Record<string, string>) {
  const result = await json<SearchResult>(await client.fetch(external + '/search', { method: 'QUERY', headers, data: cellSearch }))
  expect(result.incomplete).toBe(false)
  const hit = result.hits.find(hit => hit.entry.key === money.key)
  expect(hit).toMatchObject({ entry: { title: money.title, workshop: null }, document_handle: expect.any(String) })
  const match = result.node_hits.find(hit => hit.document_key === money.key && hit.snippet.includes(cellText))
  expect(match).toMatchObject({ document_handle: hit!.document_handle, field: 'body', score: expect.any(Number) })
  expect(match!.node_handle).toBeTruthy()
  return match!
}

test('ブラウザで再ログインして発行したPATでSSDFのセルを取得し、失効後は同じURLを拒否する', async ({ page, library, client }) => {
  await chooseAccountAction(page, 'ログアウト')
  await expect(heading(page, 'ログイン')).toBeVisible()
  const login = account(page)
  await login.getByLabel('利用者 ID', { exact: true }).fill(owner)
  await button(login, 'ログイン').click()
  await expect(userMenuButton(page)).toHaveAccessibleName(owner)

  const origin = library.url
  const workshop = (await read(page, api + '/document-header?key=' + book.key, 'documentHeader')).entry.workshop!
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  await button(options, 'API設定').click()
  await button(options, '新規発行').click()
  await options.getByLabel('トークン名', { exact: true }).fill('external-api-read')
  await options.getByLabel('Workshop', { exact: true }).selectOption(workshop)
  await options.getByLabel('Book', { exact: true }).selectOption(book.key)
  const [issuedResponse] = await Promise.all([
    page.waitForResponse(response => new URL(response.url()).pathname === tokens && response.request().method() === 'POST'),
    button(options, 'トークンを発行').click(),
  ])
  expect(issuedResponse.status()).toBe(201)
  const issued: IssuedToken = await issuedResponse.json()
  const secret = options.getByRole('group', { name: '発行したトークン', exact: true })
  await expect(secret).toBeVisible()
  expect((await secret.locator('code').textContent()) === issued.token, '発行時の秘密値を画面に表示する').toBe(true)
  await button(secret, '表示を閉じる').click()
  await expect(secret).toBeHidden()
  const headers = bearer(issued.token)
  const list = await json<{ tokens: object[] }>(await page.request.get(origin + tokens))
  expect(list.tokens).toContainEqual(expect.objectContaining({ id: issued.id, name: 'external-api-read', target: bookTarget, read: true, write: false }))
  expect(JSON.stringify(list).includes(issued.token), '一覧に発行時の秘密値が含まれる').toBe(false)
  expectStatus(await client.get(tokens, { headers }), 401)

  const match = await searchCell(client, headers)
  const browserSearch = await json<SearchResult>(await page.request.fetch(origin + api + '/search?include_handles=true', { method: 'QUERY',
    headers: mutationHeaders(origin), data: { ...cellSearch, book: book.key },
  }))
  expect(browserSearch.node_hits).toContainEqual(match)
  const path = documentPath(match.document_handle)
  const cell = nodePath(path, match.node_handle)
  const markdownExport = path + '/export?format=markdown'
  const htmlExport = path + '/export?format=html'
  const jsonExport = path + '/export?format=json'
  const jsonNodeExport = path + '/export?format=json&part=node&node=' + encodeURIComponent(match.node_handle)
  const source = await snapshot(page, money.key)
  const section = source.body!['doc-root'].children.find(node => node.type === 'section' && node.anchor === money.anchor)
  if (section?.type !== 'section') throw new Error('交換札の節がフィクスチャにありません')
  const table = section.children.find(node => node.type === 'table')
  if (!table) throw new Error('交換札の表がフィクスチャにありません')
  const row = table.body.rows[0]
  const expectedCell = row.cols[0]
  if (expectedCell.type !== 'table_cell') throw new Error('交換札の実セルがフィクスチャにありません')
  expect(expectedCell.children).toMatchObject([{ type: 'text', text: cellText }])
  expect(match.node_handle).toBe(expectedCell.key)

  const metadata = await json<Metadata>(await client.get(path + '/metadata', { headers }))
  expect(metadata).toMatchObject({ entry: { key: money.key, title: money.title }, revision: source.revision })
  expect(await json<DocumentExport>(await client.get(jsonExport, { headers }))).toEqual({ metadata, body: source.body })
  const nodes = await json<NodeList>(await client.get(path + '/nodes', { headers }))
  expect(nodes.nodes).toContainEqual({ node_handle: expectedCell.key, type: 'table_cell', parent: row.key })
  const filtered = await json<NodeList>(await client.get(path + '/nodes', { headers, params: { heading: section.heading.title } }))
  expect(filtered.nodes[0]).toMatchObject({ node_handle: section.anchor, type: 'section', heading: section.heading.title })
  expect(filtered.nodes.map(node => node.node_handle)).toContain(expectedCell.key)
  expect(await json(await client.get(path + '/section', { headers, params: { heading: section.heading.title } }))).toEqual(section)
  expect(await json<TableCell<true>>(await client.get(cell, { headers }))).toEqual(expectedCell)
  expect(await json<TableCell<true>>(await client.get(jsonNodeExport, { headers }))).toEqual(expectedCell)

  const ssdf = await client.get(path + '/ssdf', { headers })
  expectStatus(ssdf, 200)
  expect(ssdf.headers()['content-type']).toContain('application/msgpack')
  const decoded = (await wire()).decode('document', await ssdf.body())
  expect(JSON.stringify(decoded)).toContain(cellText)
  const byUrl = await client.get(external + '/ssdf', { headers, params: { url: 'sarcdoc:' + money.key } })
  expectStatus(byUrl, 200)
  expect(await byUrl.body()).toEqual(await ssdf.body())
  await library.restartContent()
  expect(await resolve(client, headers, { key: money.key })).toMatchObject({ handle: match.document_handle, revision: source.revision })
  const reopened = await client.get(path + '/ssdf', { headers })
  expectStatus(reopened, 200)
  expect(await reopened.body()).toEqual(await ssdf.body())
  const readerUrl = origin + '/?read=' + encodeURIComponent(`${owner}/sousarc/${book.id}/sprites-culture/sprites-money`)
  expect(await resolve(client, headers, { url: readerUrl })).toMatchObject({ key: money.key, revision: source.revision })

  const markdown = await client.get(markdownExport, { headers })
  expectStatus(markdown, 200)
  expect(markdown.headers()['content-type']).toContain('text/markdown')
  expect(await markdown.text()).toContain(cellText)
  const html = await client.get(htmlExport, { headers })
  expectStatus(html, 200)
  expect(html.headers()['content-type']).toContain('text/html')
  expect(await html.text()).toMatch(/<th\b[^>]*>\s*受け取るもの\s*<\/th>/)

  const byId = await json<SearchResult>(await client.fetch(external + '/search', { method: 'QUERY',
    headers, data: { ...cellSearch, query: 'sprites-money', fields: ['id'] },
  }))
  expect(byId.hits.map(hit => hit.entry.key)).toEqual([money.key])
  expect(byId.node_hits).toEqual([])

  const other = await createEmptyBook(page, origin, workshop)
  const workshopHeaders = bearer((await issue(page, origin, 'workshop-read', { kind: 'workshop', key: workshop })).token)
  const otherHandle = await resolve(client, workshopHeaders, { key: other, kind: 'book', workshop_key: workshop })
  expect(otherHandle.key).toBe(other)
  expectStatus(await client.get(documentPath(otherHandle.handle) + '/ssdf', { headers: workshopHeaders }), 204)
  expectStatus(await client.post(external + '/handles', { headers, data: { key: other } }), 404)
  expectStatus(await client.get(documentPath(otherHandle.handle) + '/ssdf', { headers }), 404)
  expectStatus(await client.patch(path, {
    headers, data: { request_id: randomUUID(), base_revision: metadata.revision, title: '読取専用で拒否する' },
  }), 403)

  page.once('dialog', dialog => dialog.accept())
  const [revoked] = await Promise.all([
    page.waitForResponse(response => new URL(response.url()).pathname === `${tokens}/${issued.id}`),
    button(options, 'external-api-readを失効').click(),
  ])
  expect(revoked.status()).toBe(204)
  await expect(button(options, 'external-api-readを失効')).toBeHidden()
  for (const warmPath of [path + '/metadata', path + '/ssdf', path + '/nodes', cell, markdownExport, htmlExport, jsonExport, jsonNodeExport]) {
    expectStatus(await client.get(warmPath, { headers }), 401)
  }
  expectStatus(await client.get(path + '/ssdf', { headers: workshopHeaders }), 200)
})

const paragraph = (text: string) => ({ type: 'paragraph' as const, children: [{ type: 'text' as const, text }] })

test('外部APIでPageを作成・更新し、仮ID付きノード編集を再送しても一度だけ適用する', async ({ page, library, client }) => {
  const { token } = await issue(page, library.url, 'external-api-write', bookTarget, true)
  const headers = bearer(token)
  const { call } = mcpCalls(client)
  const parent = await resolve(client, headers, { key: book.key, kind: 'book' })
  expect(parent.key).toBe(book.key)
  const initial = '外部APIで作成した本文'
  const body: EditableBody = {
    schema_version: 10,
    'doc-root': {
      type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '外部API' },
      children: [{ ...paragraph(initial), key: 'AAAAAAAAAAE', children: [{ type: 'text', key: 'AAAAAAAAAAI', text: initial }] }],
    },
  }
  const create = { parent_handle: parent.handle, request_id: randomUUID(), id: 'external-api-page', title: '外部APIページ', body }
  const createPage = async () => json<SaveReceipt & { document_handle: string }>(await client.post(external + '/pages', { headers, data: create }))
  const [created, repeatedCreate] = await Promise.all([createPage(), createPage()])
  expect(repeatedCreate).toEqual(created)
  expect(created.entry).toMatchObject({ parent: book.key, title: '外部APIページ', id: 'external-api-page', kind: 'page' })
  expect(created.document_handle).toBeTruthy()
  const path = documentPath(created.document_handle)
  expect(await createPage()).toEqual(created)
  const original = await snapshot(page, created.entry.key)
  expect(original).toMatchObject({ revision: created.revision, body })
  const root = body['doc-root']
  const child = await json<SaveReceipt & { document_handle: string }>(await client.post(external + '/pages', {
    headers, data: {
      parent_handle: created.document_handle, request_id: randomUUID(), title: '外部APIの子ページ',
      body: { ...body, 'doc-root': { ...root, children: [] } },
    },
  }))
  expect(child.entry.parent).toBe(created.entry.key)
  const children = await call<RelationPage>(token, 'list_document_relations', { handle: created.document_handle, relation: 'children' })
  expect(children.items.map(item => item.handle)).toEqual([child.document_handle])

  const meta = path + '/metadata'
  expect(await json<Metadata>(await client.get(meta, { headers }))).toMatchObject({ entry: created.entry, revision: created.revision })
  const heading = '外部APIで更新した見出し'
  const patch = {
    request_id: randomUUID(), base_revision: created.revision, title: '外部API更新後',
    short_summary: '外部から更新した要約', overview_markdown: '外部APIで更新した概要',
    body: { ...body, 'doc-root': { ...root, heading: { ...root.heading, title: heading } } },
  }
  const updated = await json<SaveReceipt>(await client.patch(path, { headers, data: patch }))
  expect(updated.entry).toMatchObject({ key: created.entry.key, title: patch.title })
  expect(updated.revision).not.toBe(created.revision)
  expect(await json<Metadata>(await client.get(meta, { headers }))).toMatchObject({
    entry: updated.entry, revision: updated.revision, short_summary: patch.short_summary, overview_markdown: patch.overview_markdown,
  })
  expect(await json(await client.patch(path, { headers, data: patch }))).toEqual(updated)
  expectStatus(await client.patch(path, { headers, data: { ...patch, request_id: randomUUID() } }), 409)

  const reservationsPath = path + '/node-reservations'
  const reserve = { request_id: randomUUID(), count: 2 }
  const reservation = await json<{ temp_ids: string[]; expires_at: unknown }>(await client.post(reservationsPath, { headers, data: reserve }))
  expect(new Set(reservation.temp_ids).size).toBe(2)
  expect(reservation.expires_at).toBeTruthy()
  expect(await json(await client.post(reservationsPath, { headers, data: reserve }))).toEqual(reservation)
  expectStatus(await client.post(reservationsPath, { headers, data: { ...reserve, count: 1 } }), 409)

  const [tempParagraph, tempText] = reservation.temp_ids
  const target = body['doc-root'].children[0]
  if (target.type !== 'paragraph') throw new Error('作成した段落がフィクスチャにありません')
  const inserted = '仮IDで挿入した段落'
  const replaced = '既存キーを引き継いで置換した段落'
  const before = '対象の前に挿入した段落'
  const first = '先頭の子として挿入した段落'
  const last = '末尾の子として挿入した段落'
  const editsPath = path + '/nodes'
  const edit = {
    request_id: randomUUID(), base_revision: updated.revision, operations: [
      { op: 'insert', target: target.key, position: 'after', node: {
        ...paragraph(inserted), key: tempParagraph, children: [{ type: 'text', key: tempText, text: inserted }],
      } },
      { op: 'replace', target: target.key, node: paragraph(replaced) },
      { op: 'insert', target: target.key, position: 'before', node: paragraph(before) },
      { op: 'insert', target: root.anchor, position: 'first_child', node: paragraph(first) },
      { op: 'insert', target: root.anchor, position: 'last_child', node: paragraph(last) },
    ],
  }
  const editNodes = async () => json<{ revision: string; node_keys: Record<string, string> }>(await client.patch(editsPath, { headers, data: edit }))
  const [edited, repeatedEdit] = await Promise.all([editNodes(), editNodes()])
  expect(repeatedEdit).toEqual(edited)
  expect(edited.revision).not.toBe(updated.revision)
  expect(edited.node_keys).toEqual({ [tempParagraph]: expect.stringMatching(nodeKey), [tempText]: expect.stringMatching(nodeKey) })
  const paragraphKey = edited.node_keys[tempParagraph]
  const textKey = edited.node_keys[tempText]
  expect(new Set([target.key, paragraphKey, textKey]).size).toBe(3)
  expect(await editNodes()).toEqual(edited)
  expectStatus(await client.patch(editsPath, {
    headers, data: { ...edit, operations: [{ op: 'replace', target: target.key, node: paragraph('同じ要求IDの別内容') }] },
  }), 409)
  expectStatus(await client.patch(editsPath, {
    headers, data: { ...edit, request_id: randomUUID(), operations: [edit.operations[1]] },
  }), 409)
  const rejected = '一括編集で拒否された本文'
  expectStatus(await client.patch(editsPath, {
    headers, data: {
      request_id: randomUUID(), base_revision: edited.revision,
      operations: [
        { op: 'replace', target: target.key, node: paragraph(rejected) },
        { op: 'insert', target: root.anchor, position: 'before', node: paragraph('ルートの前に挿入') },
      ],
    },
  }), 400)

  const final = await snapshot(page, created.entry.key)
  expect(final.revision).toBe(edited.revision)
  const keyedParagraph = (text: string) => ({
    type: 'paragraph', key: expect.stringMatching(nodeKey), children: [{ type: 'text', key: expect.stringMatching(nodeKey), text }],
  })
  expect(final.body!['doc-root'].children).toEqual([
    keyedParagraph(first),
    keyedParagraph(before),
    { ...paragraph(replaced), key: target.key, children: [{ type: 'text', key: expect.stringMatching(nodeKey), text: replaced }] },
    { ...paragraph(inserted), key: paragraphKey, children: [{ type: 'text', key: textKey, text: inserted }] },
    keyedParagraph(last),
  ])
  const handle = created.document_handle
  expect(await call<DocumentExport>(token, 'get_document', { handle, format: 'json' })).toMatchObject({
    metadata: { revision: edited.revision, entry: { title: patch.title } }, body: final.body,
  })
  expect(await call(token, 'get_node', { handle, node: paragraphKey, format: 'json' })).toEqual(final.body!['doc-root'].children[3])
  expect(await call(token, 'get_index', { handle })).toMatchObject({ items: [{ title: heading, node_handle: root.anchor }] })
  for (const [query, field, keys] of [
    [inserted, 'body', [created.entry.key]], [patch.overview_markdown, 'overview', [created.entry.key]],
    [patch.short_summary, 'summary', [created.entry.key]],
    [patch.title, 'title', [created.entry.key]], [initial, 'body', []], [rejected, 'body', []],
  ] as const) {
    const result = await call<SearchResult>(token, 'search', { ...cellSearch, query, fields: [field] })
    expect(result.hits.map(hit => hit.entry.key), query).toEqual(keys)
  }
})

type ToolReply<T> = { isError?: boolean; structuredContent: T }
type RpcReply<T> = { jsonrpc: string; id: number; result?: T; error?: { code: number; message: string } }

function mcpCalls(client: APIRequestContext) {
  let nextId = 0
  async function rpc<T>(token: string, method: string, params: object = {}) {
    const id = ++nextId
    const response = await client.post(mcp, {
      headers: { ...bearer(token), Accept: 'application/json, text/event-stream' },
      data: { jsonrpc: '2.0', id, method, params },
    })
    const reply = await json<RpcReply<T>>(response)
    expect(reply).toMatchObject({ jsonrpc: '2.0', id })
    return reply
  }
  async function call<T>(token: string, name: string, args: object) {
    const reply = await rpc<ToolReply<T>>(token, 'tools/call', { name, arguments: args })
    expect(reply.error).toBeUndefined()
    expect(reply.result?.isError).toBeFalsy()
    expect(reply.result?.structuredContent).toBeDefined()
    return reply.result!.structuredContent
  }

  return { rpc, call }
}

test('MCPのPATで検索した文書とセルを取得し、旧委任では検索だけが使える', async ({ page, library, client }) => {
  const origin = library.url
  const pat = await issue(page, origin, 'mcp-read', bookTarget)
  const { rpc, call } = mcpCalls(client)
  const tools = await rpc<{ tools: { name: string }[] }>(pat.token, 'tools/list')
  expect(tools.result?.tools.map(tool => tool.name).sort()).toEqual([
    'get_document', 'get_handle', 'get_index', 'get_node', 'get_section', 'list_document_relations',
    'list_nodes', 'resolve_document', 'search',
  ])
  expectStatus(await client.post(mcp, {
    headers: bearer(pat.token),
    data: { jsonrpc: '2.0', id: 1, method: 'ping', params: { _meta: { padding: 'a'.repeat(128 * 1024) } } },
  }), 413)
  const search = await call<SearchResult>(pat.token, 'search', cellSearch)
  const restMatch = await searchCell(client, bearer(pat.token))
  expect(search.node_hits).toContainEqual(restMatch)
  const document = await call<DocumentExport>(pat.token, 'get_document', { handle: restMatch.document_handle, format: 'json' })
  const source = await snapshot(page, money.key)
  expect(document.metadata).toMatchObject({ entry: { ...source.entry, workshop: null }, revision: source.revision })
  expect(document.body).toEqual(source.body)
  const cell = await call<TableCell<true>>(pat.token, 'get_node', { handle: restMatch.document_handle, node: restMatch.node_handle, format: 'json' })
  expect(cell).toMatchObject({ type: 'table_cell', key: restMatch.node_handle,
    children: [{ type: 'text', text: cellText }] })

  const browserHeaders = mutationHeaders(origin)
  const delegation = await page.request.post(origin + api + '/search/delegations', { headers: browserHeaders, data: { book: book.key } })
  expect(delegation.ok(), '旧委任の発行 HTTP ' + delegation.status()).toBe(true)
  const { token }: { token: string } = await delegation.json()
  const legacyTools = await rpc<{ tools: { name: string }[] }>(token, 'tools/list')
  expect(legacyTools.result?.tools.map(tool => tool.name)).toEqual(['search'])
  const legacy = await call<{ hits: Hit[]; incomplete: boolean }>(token, 'search', cellSearch)
  const browserSearch = await json(await page.request.fetch(origin + api + '/search', { method: 'QUERY',
    headers: browserHeaders, data: { ...cellSearch, book: book.key },
  }))
  expect(legacy.hits.map(hit => hit.entry.key)).toContain(money.key)
  expect(legacy).toEqual(browserSearch)
  const handle = restMatch.document_handle
  for (const [name, args] of [
    ['get_document', { handle }],
    ['get_handle', { handle }],
    ['list_document_relations', { handle, relation: 'hierarchy' }],
  ] as const) {
    const denied = await rpc<ToolReply<unknown>>(token, 'tools/call', { name, arguments: args })
    expect(Boolean(denied.error || denied.result?.isError), name).toBe(true)
  }
  for (const path of [documentPath(handle) + '/ssdf', handlePath(handle), relationPath(handle) + '?relation=hierarchy']) {
    expectStatus(await client.get(path, { headers: bearer(token) }), 401)
  }
})

type Relation = 'hierarchy' | 'siblings' | 'tags' | 'tag_members' | 'shared_tags' | 'outgoing_links' | 'incoming_links'
type Include = 'description' | 'snippet'
type DisplayFields = {
  kind: Entry['kind']
  title: string
  id?: string
  summary?: string
  description?: { format: 'markdown'; text: string }
  snippet?: { type: 'body_lead'; text: string }
}
type RelationItem = DisplayFields & { handle: string }
type RelationPage = { parent?: RelationItem | null; items: RelationItem[]; next_cursor?: string }
type HandleDetails = {
  handle: string
  expires_at: number
  document: DisplayFields & { key: string; revision: string }
}

function relationRequests(client: APIRequestContext, headers: Record<string, string>) {
  return {
    relations: async (handle: string, relation: Relation, params: { hops?: number | string; limit?: number; cursor?: string; include?: string } = {}) =>
      json<RelationPage>(await client.get(relationPath(handle), { headers, params: { relation, ...params } })),
    getHandle: async (handle: string, include?: Include[]) =>
      json<HandleDetails>(await client.get(handlePath(handle), { headers, params: include ? { include: include.join(',') } : undefined })),
  }
}

test('公開HTTPSでツリー順、Tagの付与、委任の範囲をたどる', async ({ page, library, client }) => {
  const origin = library.url
  const root = await read(page, api + '/document-header?key=' + book.key, 'documentHeader')
  const workshop = root.entry.workshop!
  const [localTag] = root.tags
  expect(localTag).toMatchObject({ id: 'sprites-setting', scope: 'book' })
  const workshopTag = await createLibraryEntry(page, origin, {
    action: 'create_tag', workshop_key: workshop, book_key: null,
    request_id: randomUUID(), title: '工房で共有するタグ', id: 'external-api-workshop-tag',
  })
  const otherBook = await createEmptyBook(page, origin, workshop)

  const token = (await issue(page, origin, 'book-relations', bookTarget)).token
  const workshopToken = (await issue(page, origin, 'workshop-relations', { kind: 'workshop', key: workshop }, true)).token
  const headers = bearer(token)
  const workshopHeaders = bearer(workshopToken)
  const { relations, getHandle } = relationRequests(client, headers)
  const { relations: workshopRelations } = relationRequests(client, workshopHeaders)
  const { call, rpc } = mcpCalls(client)
  const bookHandle = (await resolve(client, headers, { key: book.key })).handle
  const otherHandle = (await resolve(client, workshopHeaders, { key: otherBook })).handle

  const fullTree = await relations(bookHandle, 'hierarchy')
  expect(fullTree.parent).toBeNull()
  expect(fullTree.items.map(item => [item.kind, item.id])).toEqual([
    ['page', life.id], ['page', 'sprites-culture'], ['tag', localTag.id],
  ])
  const [lifeItem, cultureItem, localTagItem] = fullTree.items
  expect(lifeItem).toEqual({
    handle: expect.stringMatching(nodeKey), kind: 'page', title: life.title, id: life.id,
  })
  expect((await getHandle(localTagItem.handle, ['snippet'])).document).not.toHaveProperty('snippet')
  expectStatus(await client.get(relationPath(bookHandle), { headers, params: { relation: 'hierarchy', limit: 101 } }), 400)
  const first = await relations(bookHandle, 'hierarchy', { limit: 1 })
  expect(first.parent).toBeNull()
  expect(first.items).toEqual([lifeItem])
  expect(first.next_cursor).toEqual(expect.any(String))
  const next = await relations(bookHandle, 'hierarchy', { cursor: first.next_cursor, limit: 1 })
  expect(next.parent).toBeNull()
  expect(next.items).toEqual([cultureItem])
  expect(next.next_cursor).toEqual(expect.any(String))
  const last = await relations(bookHandle, 'hierarchy', { cursor: next.next_cursor, limit: 1 })
  expect(last.parent).toBeNull()
  expect(last.items).toEqual([localTagItem])
  expect(last.next_cursor).toBeUndefined()

  const cultureTree = await relations(cultureItem.handle, 'hierarchy')
  expect(cultureTree.parent).toMatchObject({ handle: bookHandle, kind: 'book', id: book.id })
  expect(cultureTree.items.map(item => item.id)).toEqual(['sprites-education', 'sprites-technology', 'sprites-money'])
  const moneyItem = cultureTree.items[2]
  const leaf = await relations(moneyItem.handle, 'hierarchy')
  expect(leaf.parent).toEqual(cultureItem)
  expect(leaf.items).toEqual([])
  const exactAncestors = await relations(moneyItem.handle, 'hierarchy', { hops: '2..=2' })
  expect(exactAncestors).toEqual({ ancestors: [{ ...cultureTree.parent, hop: 2 }], items: [] })
  const ancestorPage = await relations(cultureItem.handle, 'hierarchy', { hops: 2, limit: 1 })
  expect(ancestorPage).toEqual({
    ancestors: [{ ...cultureTree.parent, hop: 1 }], items: [], next_cursor: expect.any(String),
  })
  const childPage = await call<RelationPage>(token, 'list_document_relations', {
    handle: cultureItem.handle, relation: 'hierarchy', hops: { min: 1, max: 2 }, limit: 1, cursor: ancestorPage.next_cursor,
  })
  expect(childPage).toMatchObject({ ancestors: [], items: [{ ...cultureTree.items[0], hop: 1 }] })
  for (const hops of [1, '1..=1']) {
    expect(await relations(bookHandle, 'hierarchy', { hops, limit: 1 })).toEqual(first)
  }
  const siblings = await call<RelationPage>(token, 'list_document_relations', {
    handle: moneyItem.handle, relation: 'siblings',
  })
  expect(siblings).not.toHaveProperty('parent')
  expect(siblings.items).toEqual(cultureTree.items.slice(0, 2))
  expect((await getHandle(moneyItem.handle)).document).toMatchObject({ key: money.key, title: money.title })

  expect((await relations(bookHandle, 'siblings')).items).toEqual([])
  expect((await workshopRelations(bookHandle, 'siblings')).items).toEqual([
    { handle: otherHandle, kind: 'book', id: 'external-api-other', title: '別の本' },
  ])
  expectStatus(await client.get(handlePath(otherHandle), { headers }), 404)
  expectStatus(await client.get(relationPath(otherHandle), { headers, params: { relation: 'hierarchy' } }), 404)
  const denied = await rpc<ToolReply<unknown>>(token, 'tools/call', {
    name: 'get_handle', arguments: { handle: otherHandle },
  })
  expect(Boolean(denied.error || denied.result?.isError)).toBe(true)

  const unassigned = await createLibraryEntry(page, origin, {
    action: 'create_tag', workshop_key: workshop, book_key: book.key,
    request_id: randomUUID(), title: '未付与のBookタグ', id: 'external-api-unassigned',
  })
  expect(await json(await client.get(relationPath(bookHandle), {
    headers, params: { relation: 'hierarchy', cursor: first.next_cursor!, limit: 1 },
  }), 409)).toEqual({ error: 'stale_cursor' })
  expect((await relations(bookHandle, 'hierarchy')).items.map(item => item.id)).toEqual([
    life.id, cultureItem.id, localTag.id, unassigned.id,
  ])
  expect((await relations(localTagItem.handle, 'siblings')).items.map(item => item.id)).toEqual([unassigned.id])

  for (const [key, tagChanges] of [
    [book.key, { [workshopTag.key]: true }],
    [life.key, { [localTag.key]: true, [workshopTag.key]: true }],
    [otherBook, { [workshopTag.key]: true }],
  ] as const) {
    const target = await resolve(client, workshopHeaders, { key })
    await json<SaveReceipt>(await client.patch(documentPath(target.handle), {
      headers: workshopHeaders,
      data: { request_id: randomUUID(), base_revision: target.revision, tag_changes: tagChanges },
    }))
  }
  const bookTags = await relations(bookHandle, 'tags')
  expect(bookTags).not.toHaveProperty('parent')
  expect(bookTags.items).toEqual([localTagItem])
  expect((await relations(lifeItem.handle, 'tags')).items).toEqual([localTagItem])
  const workshopTags = await workshopRelations(bookHandle, 'tags')
  expect(workshopTags.items.map(item => item.id)).toEqual([localTag.id, workshopTag.id])
  expect((await relations(localTagItem.handle, 'tag_members')).items.map(item => item.handle)).toEqual([bookHandle, lifeItem.handle])
  expect((await workshopRelations(workshopTags.items[1].handle, 'tag_members')).items.map(item => item.handle)).toEqual([
    bookHandle, lifeItem.handle, otherHandle,
  ])
  expect((await relations(bookHandle, 'shared_tags')).items).toEqual([lifeItem])
  expect((await workshopRelations(bookHandle, 'shared_tags')).items.map(item => item.handle)).toEqual([lifeItem.handle, otherHandle])
  for (const [handle, relation] of [
    [bookHandle, 'tags'], [localTagItem.handle, 'tag_members'], [bookHandle, 'shared_tags'],
  ] as const) {
    expect(await call<RelationPage>(token, 'list_document_relations', { handle, relation })).toEqual(await relations(handle, relation))
  }
  expect((await relations(cultureItem.handle, 'tags')).items).toEqual([])
  for (const handle of [cultureItem.handle, lifeItem.handle]) {
    const { document } = await getHandle(handle)
    await json(await client.patch(documentPath(handle), {
      headers: workshopHeaders, data: { request_id: randomUUID(), base_revision: document.revision, tag_changes: { [unassigned.key]: true } },
    }))
  }
  const relatedByTags = await relations(bookHandle, 'shared_tags', { hops: '2..=2' })
  expect(relatedByTags.items).toContainEqual({ ...cultureItem, hop: 2 })
  for (const [source, relation] of [[bookHandle, 'tags'], [localTagItem.handle, 'tag_members'], [moneyItem.handle, 'siblings']] as const) {
    expect((await relations(source, relation, { hops: '2..=2' })).items).toEqual([])
  }
  const current = await getHandle(lifeItem.handle)
  await json(await client.patch(documentPath(lifeItem.handle), {
    headers: workshopHeaders,
    data: { request_id: randomUUID(), base_revision: current.document.revision, tag_changes: { [localTag.key]: false } },
  }))
  const members = await call<RelationPage>(token, 'list_document_relations', { handle: localTagItem.handle, relation: 'tag_members' })
  expect(members.items.map(item => item.handle)).toEqual([bookHandle])

  const sameTitle = await json<SaveReceipt>(await client.post(external + '/pages', {
    headers: workshopHeaders, data: {
      parent_handle: otherHandle, request_id: randomUUID(), title: life.title, body: linkBody(life.title, '同じタイトルのBook範囲外文書'),
    },
  }))
  const query = { ...cellSearch, query: life.title, fields: ['title'] }
  expect((await call<SearchResult>(token, 'search', query)).hits.map(hit => hit.entry.key)).toEqual([life.key])
  expect((await call<SearchResult>(workshopToken, 'search', query)).hits.map(hit => hit.entry.key).sort()).toEqual(
    [life.key, sameTitle.entry.key].sort(),
  )
  const narrowed = await call<SearchResult>(workshopToken, 'search', { ...query, workshop, book: book.key })
  expect(narrowed.hits.map(hit => hit.entry.key)).toEqual([life.key])
  const outsideGrant = await rpc<ToolReply<unknown>>(token, 'tools/call', { name: 'search', arguments: { ...query, book: otherBook } })
  expect(outsideGrant.result?.isError).toBe(true)
})

function linkBody(title: string, lead: string, hrefs: string[] = []): EditableBody {
  const key = (index: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, index]).toString('base64url')
  const body: EditableBody = {
    schema_version: 10,
    'doc-root': {
      type: 'section', anchor: key(0), heading: { level: 1, title },
      children: [{ type: 'paragraph', key: key(1), children: [{ type: 'text', key: key(2), text: lead }] }],
    },
  }
  if (hrefs.length) {
    body['doc-root'].children.push({
      type: 'paragraph', key: key(3),
      children: hrefs.map((href, index) => ({
        type: 'link', key: key(4 + index * 2), href,
        children: [{ type: 'text', key: key(5 + index * 2), text: '参照先' }],
      })),
    })
  }
  return body
}

test('公開RESTとMCPでリンクを双方向にたどり、文書ハンドルと明示リンクを維持する', async ({ page, library, client }) => {
  const origin = library.url
  const token = (await issue(page, origin, 'book-links', bookTarget, true)).token
  const headers = bearer(token)
  const { relations, getHandle } = relationRequests(client, headers)
  const { call } = mcpCalls(client)
  const parent = await resolve(client, headers, { key: book.key })
  const workshop = (await read(page, api + '/document-header?key=' + book.key, 'documentHeader')).entry.workshop!
  const outsideKey = await createEmptyBook(page, origin, workshop)
  const workshopHeaders = bearer((await issue(page, origin, 'workshop-links', { kind: 'workshop', key: workshop }, true)).token)
  const { relations: workshopRelations } = relationRequests(client, workshopHeaders)
  const outside = await resolve(client, workshopHeaders, { key: outsideKey })

  async function createPage(id: string | null, title: string, body: EditableBody, descriptions: DocumentDescriptions = {}) {
    return json<SaveReceipt & { document_handle: string }>(await client.post(external + '/pages', {
      headers,
      data: { parent_handle: parent.handle, request_id: randomUUID(), id, title, body, ...descriptions },
    }))
  }
  async function target(id: string) {
    return createPage(id, id, linkBody(id, 'リンク先の本文です。'))
  }
  const explicit = await target('explicit-only')
  const inline = await target('inline-link')
  const overview = await target('overview-only')
  const inlineUrl = await target('inline-url')
  const overviewUrl = await target('overview-url')
  const allTargets = [explicit, inline, overview, inlineUrl, overviewUrl]

  const uri = (key: string) => 'sarcdoc:' + key
  const readUrl = (id: string, base = origin) =>
    base + '/?read=' + encodeURIComponent(owner + '/sousarc/' + book.id + '/' + id)
  const explicitLinks = [
    { href: uri(explicit.entry.key) + '#AAAAAAAAAAA', label: '明示リンク' },
    { href: uri(inline.entry.key), label: '同じリンク先' },
  ]
  const lead = 'リンクをたどるための本文です。'
  const body = linkBody('参照元', lead, [uri(inline.entry.key), readUrl(inlineUrl.entry.id!)])
  const overviewMarkdown = [
    '[概要内の参照先](' + uri(overview.entry.key) + ')',
    '[本文と同じ参照先](' + uri(inline.entry.key) + ')',
    '[同一オリジンの閲覧URL](' + readUrl(overviewUrl.entry.id!) + ')',
    '[別オリジン](' + readUrl(life.id, 'https://another.example.test') + ')',
  ].join('\n\n')
  const shortSummary = '文書への参照をまとめます。'
  const source = await createPage(null, '参照元', { ...body, metadata: { links: explicitLinks } }, {
    short_summary: shortSummary, overview_markdown: overviewMarkdown,
  })
  const handle = source.document_handle
  const sourceItem = { handle, kind: 'page', title: source.entry.title, summary: shortSummary }
  const sourceFields = { kind: 'page', key: source.entry.key, revision: source.revision, title: source.entry.title, summary: shortSummary }
  const description = { format: 'markdown', text: overviewMarkdown }
  const snippet = { type: 'body_lead', text: expect.stringContaining(lead) }

  expect((await relations(handle, 'outgoing_links')).items.map(item => item.handle)).toEqual(
    allTargets.map(target => target.document_handle),
  )
  for (const target of allTargets) {
    const incoming = await relations(target.document_handle, 'incoming_links')
    expect(incoming).not.toHaveProperty('parent')
    expect(incoming.items).toEqual([sourceItem])
  }
  expect((await relations(inline.document_handle, 'incoming_links', { include: 'description' })).items).toEqual([
    { ...sourceItem, description },
  ])
  expect((await relations(inline.document_handle, 'incoming_links', { include: 'snippet' })).items).toEqual([
    { ...sourceItem, snippet },
  ])
  const withIncludes = await relations(inline.document_handle, 'incoming_links', { include: 'description,snippet' })
  expect(withIncludes.items).toEqual([{ ...sourceItem, description, snippet }])
  expect(await call<RelationPage>(token, 'list_document_relations', {
    handle: inline.document_handle, relation: 'incoming_links', include: ['description', 'snippet'],
  })).toEqual(withIncludes)

  const lifetime = 7 * 24 * 60 * 60
  const nowInSeconds = () => Math.floor(Date.now() / 1000)
  const earliestExpiry = nowInSeconds() + lifetime
  const summary = await getHandle(handle)
  expect(summary).toEqual({ handle, expires_at: expect.any(Number), document: sourceFields })
  expect(summary.expires_at).toBeGreaterThanOrEqual(earliestExpiry)
  expect(summary.expires_at).toBeLessThanOrEqual(nowInSeconds() + lifetime)
  expect((await getHandle(handle, ['description'])).document).toEqual({ ...sourceFields, description })
  expect((await getHandle(handle, ['snippet'])).document).toEqual({ ...sourceFields, snippet })
  const mcpSummary = await call<HandleDetails>(token, 'get_handle', { handle, include: ['description', 'snippet'] })
  expect(mcpSummary).toEqual({ handle, expires_at: expect.any(Number), document: { ...sourceFields, description, snippet } })
  expect((await getHandle(inline.document_handle, ['description', 'snippet'])).document).not.toHaveProperty('description')

  const links = [...explicitLinks, { href: uri(source.entry.key) }, {
    href: origin + '/?read=' + encodeURIComponent(owner + '/sousarc/external-api-other'),
  }]
  const patch = { request_id: randomUUID(), base_revision: source.revision, links }
  const saved = await json<SaveReceipt>(await client.patch(documentPath(handle), { headers, data: patch }))
  expect(saved.revision).not.toBe(source.revision)
  expect(await json(await client.patch(documentPath(handle), { headers, data: patch }))).toEqual(saved)
  expectStatus(await client.patch(documentPath(handle), {
    headers, data: { request_id: randomUUID(), base_revision: source.revision, links: [] },
  }), 409)
  expectStatus(await client.patch(documentPath(handle), {
    headers, data: { request_id: randomUUID(), base_revision: saved.revision, links: [], body: { ...body, metadata: { links } } },
  }), 400)

  await json<SaveReceipt>(await client.patch(documentPath(outside.handle), {
    headers: workshopHeaders, data: { request_id: randomUUID(), base_revision: outside.revision, links: [{ href: uri(source.entry.key) }] },
  }))
  const targetHandles = allTargets.map(target => target.document_handle)
  expect((await relations(handle, 'outgoing_links')).items.map(item => item.handle)).toEqual(targetHandles)
  expect((await workshopRelations(handle, 'outgoing_links')).items.map(item => item.handle)).toEqual([...targetHandles, outside.handle])
  expect((await relations(handle, 'incoming_links')).items).toEqual([])
  expect((await workshopRelations(handle, 'incoming_links')).items.map(item => item.handle)).toEqual([outside.handle])
  expect((await workshopRelations(outside.handle, 'incoming_links')).items).toEqual([sourceItem])

  const replacement = await json<SaveReceipt>(await client.patch(documentPath(handle), {
    headers, data: { request_id: randomUUID(), base_revision: saved.revision, body },
  }))
  const exportPath = documentPath(handle) + '/export?format=json'
  const exported = await json<{ body: EditableBody }>(await client.get(exportPath, { headers }))
  expect(exported.body).toMatchObject({ schema_version: 10, metadata: { links } })

  await library.restartContent()
  expect((await relations(handle, 'outgoing_links')).items.map(item => item.handle)).toEqual(targetHandles)
  expect(await call<HandleDetails>(token, 'get_handle', { handle })).toMatchObject({
    handle, document: { ...sourceFields, revision: replacement.revision },
  })
  await expect.poll(async () => (await getHandle(handle)).expires_at).toBeGreaterThan(summary.expires_at)

  await json<SaveReceipt>(await client.patch(documentPath(handle), {
    headers, data: { request_id: randomUUID(), base_revision: replacement.revision, links: [] },
  }))
  expect((await relations(handle, 'outgoing_links')).items.map(item => item.handle)).toEqual(targetHandles.slice(1))
  expect((await relations(explicit.document_handle, 'incoming_links')).items).toEqual([])
  expect((await json<{ body: EditableBody }>(await client.get(exportPath, { headers }))).body.metadata?.links ?? []).toEqual([])
})

test('複数ホップのリンク列を最短距離で絞り、権限外の中継先を除く', async ({ page, library, client }) => {
  const token = (await issue(page, library.url, 'link-neighborhood', bookTarget, true)).token
  const headers = bearer(token)
  const workshop = (await read(page, api + '/document-header?key=' + book.key, 'documentHeader')).entry.workshop!
  const wide = (await issue(page, library.url, 'workshop-neighborhood', { kind: 'workshop', key: workshop }, true)).token
  const wideHeaders = bearer(wide)
  const outside = await resolve(client, wideHeaders, { key: await createEmptyBook(page, library.url, workshop) })
  const parent = await resolve(client, headers, { key: book.key })
  type Created = SaveReceipt & { document_handle: string }
  async function create(title: string, hrefs: string[] = []) {
    return json<Created>(await client.post(external + '/pages', {
      headers, data: { parent_handle: parent.handle, request_id: randomUUID(), title,
        body: { ...linkBody(title, title), metadata: { links: hrefs.map(href => ({ href })) } } },
    }))
  }
  const end = await create('D')
  const c = await create('C', ['sarcdoc:' + end.entry.key])
  const readerUrl = library.url + '/?read=' + encodeURIComponent(owner + '/sousarc/' + book.id + '/@' + c.entry.key)
  const b = await create('B', [readerUrl])
  const a = await create('A', ['sarcdoc:' + b.entry.key, 'sarcdoc:' + outside.key])
  const hiddenPathEnd = await create('別のBook経由')
  async function setLinks(handle: string, revision: string, keys: string[], auth = headers) {
    return json<SaveReceipt>(await client.patch(documentPath(handle), { headers: auth,
      data: { request_id: randomUUID(), base_revision: revision, links: keys.map(key => ({ href: 'sarcdoc:' + key })) },
    }))
  }
  await setLinks(outside.handle, outside.revision, [hiddenPathEnd.entry.key], wideHeaders)
  await setLinks(end.document_handle, end.revision, [a.entry.key])
  const path = relationPath(a.document_handle)
  const { relations } = relationRequests(client, headers)
  const { call } = mcpCalls(client)
  for (const [hops, arg, expected] of [
    [2, 2, [[b, 1], [c, 2]]],
    ['2..=2', { min: 2, max: 2 }, [[c, 2]]],
    ['2..=3', { min: 2, max: 3 }, [[c, 2], [end, 3]]],
    [8, 8, [[b, 1], [c, 2], [end, 3]]],
  ] as const) {
    const result = await relations(a.document_handle, 'outgoing_links', { hops })
    expect(result).toMatchObject({ items: expected.map(([doc, hop]) => ({ handle: doc.document_handle, hop })) })
    expect(await call(token, 'list_document_relations', { handle: a.document_handle, relation: 'outgoing_links', hops: arg })).toEqual(result)
  }
  const direct = await relations(a.document_handle, 'outgoing_links')
  expect(direct.items).toHaveLength(1)
  expect(direct.items[0]).not.toHaveProperty('hop')
  expect((await relationRequests(client, wideHeaders).relations(a.document_handle, 'outgoing_links', { hops: '2..=2' })).items)
    .toContainEqual(expect.objectContaining({ handle: hiddenPathEnd.document_handle, hop: 2 }))
  const first = await relations(a.document_handle, 'outgoing_links', { hops: 3, limit: 1 })
  const params = { relation: 'outgoing_links', hops: '1..=3', limit: 1, cursor: first.next_cursor! }
  expect((await json<RelationPage>(await client.get(path, { headers, params }))).items[0]).toMatchObject({ handle: c.document_handle, hop: 2 })
  expectStatus(await client.get(path, { headers, params: { ...params, hops: 2 } }), 400)
  await setLinks(a.document_handle, a.revision, [b.entry.key, c.entry.key])
  expect(await json(await client.get(path, { headers, params }), 409)).toEqual({ error: 'stale_cursor' })
  expect((await relations(a.document_handle, 'outgoing_links', { hops: '2..=2' })).items)
    .toMatchObject([{ handle: end.document_handle, hop: 2 }])
  const incoming = await relations(end.document_handle, 'incoming_links', { hops: 2 })
  expect(incoming.items.map(item => item.handle)).toEqual([c, b, a].map(doc => doc.document_handle))
})

for (const maximum of [2, 12]) {
  test.describe('TOMLのホップ上限 ' + maximum, () => {
    test.use({ maxRelationHops: maximum })
    test('RESTとMCPが設定上限を適用する', async ({ page, library, client }) => {
      const token = (await issue(page, library.url, 'relation-limit', bookTarget)).token
      const headers = bearer(token)
      const { handle } = await resolve(client, headers, { key: book.key })
      const { call, rpc } = mcpCalls(client)
      const catalog = await rpc<{ tools: { name: string; inputSchema: object }[] }>(token, 'tools/list')
      const tool = catalog.result?.tools.find(tool => tool.name === 'list_document_relations')
      expect(tool?.inputSchema).toMatchObject({ properties: { hops: {
        default: 1, oneOf: [
          { type: 'integer', maximum },
          { type: 'object', properties: { min: { maximum }, max: { maximum } } },
        ],
      } } })
      const get = (hops: number) => client.get(relationPath(handle), { headers, params: { relation: 'hierarchy', hops } })
      const expected = await json(await get(maximum))
      expect(await call(token, 'list_document_relations', { handle, relation: 'hierarchy', hops: maximum })).toEqual(expected)
      expectStatus(await get(maximum + 1), 400)
      const invalid = await rpc<ToolReply<unknown>>(token, 'tools/call', {
        name: 'list_document_relations', arguments: { handle, relation: 'hierarchy', hops: maximum + 1 },
      })
      expect(Boolean(invalid.error || invalid.result?.isError)).toBe(true)
    })
  })
}

test('表関数の部分編集は v12 へ昇版し、輸入された結果を REST と MCP で同じように取得・検索できる', async ({ page, client, library }) => {
  const { reader, imported } = await seedTableImport(page)
  const { token } = await issue(page, library.url, 'table-functions', bookTarget, true)
  const headers = bearer(token)
  const { handle, revision } = await resolve(client, headers, { key: money.key })
  const path = documentPath(handle)
  const local = { type: 'table', header: { metadata: {}, settings: {} }, body: {
    rows: [{ type: 'table_row', cols: [
      { type: 'table_cell', children: [{ type: 'text', text: '21' }] },
      { type: 'function_cell', formula: { language_version: 2, source: 'sum(column(self, 0)) * 2' } },
    ] }],
  } }
  const edit = { request_id: randomUUID(), base_revision: revision,
    operations: [{ op: 'insert', target: imported, position: 'after', node: local }] }
  const saved = await json<SaveReceipt>(await client.patch(path + '/nodes', { headers, data: edit }))
  const stored = (await snapshot(page, money.key)).body!
  expect(stored.schema_version).toBe(12)
  expect(stored['doc-root'].children).toMatchObject([reader['doc-root'].children[0], local])
  expectStatus(await client.patch(path, { headers, data: {
    request_id: randomUUID(), base_revision: saved.revision, body: reader,
  } }), 400)
  const params = { resolution: 'resolved' }
  const rest = await client.get(path + '/export', { headers, params })
  expectStatus(rest, 200)
  const md = await rest.text()
  for (const value of ['24', '未登録', '72', '42']) expect(md).toContain('>' + value + '<')
  expect(md).not.toMatch(/lookup_row|sum\(|Beryllium/)
  const { rpc, call } = mcpCalls(client)
  const reply = await rpc<{ content: { text: string }[] }>(token, 'tools/call', {
    name: 'get_document', arguments: { ...params, handle },
  })
  expect(reply.result!.content[0].text).toBe(md)
  const query = { ...cellSearch, ...params, book: book.key, query: '未登録' }
  const result = await json<SearchResult>(await client.fetch(external + '/search', { method: 'QUERY', headers, data: query }))
  const viaMcp = await call<SearchResult>(token, 'search', query)
  for (const found of [result, viaMcp]) {
    expect(found.node_hits).toContainEqual(expect.objectContaining({ document_key: money.key, node_handle: imported, snippet: '未登録' }))
  }
})

test('折りたたみの外に表示する出典だけを展開した annotated に含める', async ({ page, client, library }) => {
  const { imported, retrieved, destination } = await seedReferences(page, life.key, false)
  const host = destination['doc-root'].children[1]
  if (host.type !== 'section') throw new Error('expected a section')
  const [visible, hidden] = host.children
  const missing = 'Q000000009A'
  destination['doc-root'].children = [visible, {
    type: 'collapse', key: 'Q000000008A', default_close: false, title: '追記',
    children: [hidden, { type: 'block_reference', key: missing, ref: {
      kind: 'index', document: '01900123-4567-7000-8000-000000000099',
    } }],
  }]
  await replaceBody(page, money.key, destination)
  const grant = await issue(page, library.url, 'folded', bookTarget)
  const headers = bearer(grant.token)
  const { handle } = await resolve(client, headers, { key: money.key })
  const { rpc } = mcpCalls(client)
  type View = { sources: { node_handle: string }[]; diagnostics: { node_handle: string; issue: string }[]
    collapses: { omitted: boolean }[] }
  for (const expanded of [false, true]) {
    const params = { resolution: 'resolved', format: 'annotated', ...(expanded && { expand_collapses: true }) }
    const view = await json<View>(await client.get(documentPath(handle) + '/export', { headers, params }))
    expect(view.collapses[0].omitted).toBe(!expanded)
    expect(view.sources.map(source => source.node_handle)).toEqual(expanded ? [imported, retrieved] : [imported])
    expect(view.diagnostics).toEqual(expanded ? [{ node_handle: missing, issue: 'unavailable' }] : [])
    const { result } = await rpc<ToolReply<View>>(grant.token, 'tools/call', {
      name: 'get_document', arguments: { ...params, handle },
    })
    expect(result!.structuredContent.sources).toEqual(view.sources)
    expect(result!.structuredContent.diagnostics).toEqual(view.diagnostics)
  }
})

test('読取りでは既定で別の本の語と関数の表示値を利用し、文書取得と検索で委任範囲を守る', async ({ page, client, library }) => {
  const origin = library.url
  const workshop = (await snapshot(page, book.key)).entry.workshop!
  const other = await createEmptyBook(page, origin, workshop)
  const { anchor, imported, snippet, retrieved } = await seedReferences(page, other)
  const wide = await issue(page, origin, 'reference-workshop', { kind: 'workshop', key: workshop })
  const narrow = await issue(page, origin, 'reference-book', bookTarget)
  const wideHeaders = bearer(wide.token), narrowHeaders = bearer(narrow.token)
  const { handle, revision } = await resolve(client, wideHeaders, { key: money.key })
  const path = documentPath(handle) + '/export'
  const projected = { resolution: 'resolved' }
  const { rpc, call } = mcpCalls(client)
  type Annotation = { markdown: string; sources: { node_handle: string; document: string; title: string }[]
    diagnostics: { node_handle: string; issue: string }[] }
  type MarkdownReply = ToolReply<Omit<Annotation, 'markdown'>> & { content: { type: string; text: string }[] }
  const get = (token: string, args: object) => rpc<MarkdownReply>(token, 'tools/call', {
    name: 'get_document', arguments: { handle, ...args },
  })

  await test.step('解決済みを既定とし、原文にも切り替えられる', async () => {
    const raw = await client.get(path, { headers: wideHeaders, params: { resolution: 'source' } })
    expectStatus(raw, 200)
    const source = await raw.text()
    expect(source).toContain('輸入')
    expect(source).not.toContain(sourceText)
    expect((await get(wide.token, { resolution: 'source' })).result!.content[0].text).toEqual(source)
    const response = await client.get(path, { headers: wideHeaders })
    expectStatus(response, 200)
    expect(response.headers()['content-type']).toContain('text/markdown')
    expect(response.headers()['cache-control']).toContain('no-store')
    const markdown = await response.text()
    expect(markdown).toContain(sourceText)
    expect(markdown).toContain(displayNumber)
    expect(markdown).not.toContain(expression)
    expect(markdown.match(/出典/g)).toHaveLength(1)
    expect(markdown).toContain('sarcdoc:' + money.key + '#' + anchor)
    expect((await get(wide.token, projected)).result!.content[0].text).toEqual(markdown)
    const params = { ...projected, format: 'annotated', expected_revision: revision }
    const result = await json<Annotation>(await client.get(path, { headers: wideHeaders, params }))
    expect(result.markdown).toContain(sourceText)
    expect(result.diagnostics).toEqual([])
    expect(result.sources.filter(s => s.document === other).map(s => s.node_handle)).toEqual([imported, retrieved, snippet])
    const mcpView = (await get(wide.token, params)).result!
    expect(mcpView.content[0].text).toContain(sourceText)
    expect(mcpView.structuredContent.sources).toEqual(result.sources)
    expect(mcpView.structuredContent.diagnostics).toEqual(result.diagnostics)
    expectStatus(await client.get(path, { headers: wideHeaders, params: { ...projected, format: 'json' } }), 400)
    expect((await get(wide.token, {})).result!.content[0].text).toEqual(markdown)
    for (const format of ['markdown', 'html', 'text']) {
      const partial = await client.get(path, { headers: wideHeaders, params: { format, part: 'node', node: imported } })
      expectStatus(partial, 200)
      expect(await partial.text()).toContain(sourceText)
      const section = await client.get(documentPath(handle) + '/section', { headers: wideHeaders, params: { format, heading: '出発' } })
      expectStatus(section, 200)
      expect(await section.text()).toContain(sourceText)
    }
    for (const [name, target] of [['get_section', { heading: '出発' }], ['get_node', { node: imported }]] as const) {
      const reply = await rpc<MarkdownReply>(wide.token, 'tools/call', { name, arguments: { handle, ...target } })
      expect(reply.result!.content[0].text).toContain(sourceText)
      const sourceReply = await rpc<MarkdownReply>(wide.token, 'tools/call', {
        name, arguments: { handle, ...target, resolution: 'source' },
      })
      expect(sourceReply.result!.content[0].text).toContain('輸入')
    }
    expect((await get(wide.token, { ...projected, format: 'json_markdown' })).result!.content[0].text).toEqual(markdown)
  })

  await test.step('検索対象の本と参照元の閲覧範囲を区別する', async () => {
    const request = { ...cellSearch, book: book.key, query: sourceText }
    const rest = (headers: Record<string, string>, input: object) => client.fetch(external + '/search', {
      method: 'QUERY', headers, data: { ...request, ...input },
    }).then(r => json<SearchResult>(r))
    expect((await rest(wideHeaders, {})).hits).toEqual([])
    const result = await rest(wideHeaders, projected)
    expect(result.incomplete).toBe(false)
    expect(result.hits.map(hit => hit.entry.key)).toEqual([money.key])
    expect(result.hits[0].anchor).toBe(anchor)
    expect(result.hits[0].snippet).toBe(sourceText)
    expect([imported, snippet]).toContain(result.hits[0].reference_key)
    expect(result.node_hits.map(hit => hit.node_handle)).toEqual(expect.arrayContaining([imported, snippet]))
    const rpcResult = await call<SearchResult>(wide.token, 'search', { ...request, ...projected })
    expect(rpcResult.hits.map(hit => hit.entry.key)).toEqual([money.key])
    expect(rpcResult.hits[0].reference_key).toBe(result.hits[0].reference_key)
    expect((await rest(wideHeaders, { query: displayNumber })).hits).toEqual([])
    const number = await rest(wideHeaders, { ...projected, query: displayNumber })
    expect(number.node_hits.map(hit => hit.node_handle)).toContain(retrieved)
    // Keep the spaces in the authored expression in a single exact term.
    const formula = { book: other, query: '', condition: { term: expression } }
    expect((await rest(wideHeaders, formula)).hits.map(hit => hit.entry.key)).toEqual([other])
    expect((await rest(wideHeaders, { ...formula, ...projected })).hits).toEqual([])
    expect((await rest(narrowHeaders, projected)).hits).toEqual([])
    const delegated = await page.request.post(origin + api + '/search/delegations', {
      headers: mutationHeaders(origin), data: { book: book.key },
    })
    expect(delegated.ok()).toBe(true)
    const { token } = await delegated.json()
    const legacy = await call<SearchResult>(token, 'search', { ...cellSearch, query: sourceText, ...projected })
    expect(legacy.hits).toEqual([])
  })

  await test.step('同じ利用者の狭い委任に、直前の展開結果や別の本の識別子を渡さない', async () => {
    const params = { ...projected, format: 'annotated' }
    const denied = await json<Annotation>(await client.get(path, { headers: narrowHeaders, params }))
    expect(denied.markdown).toContain('参照先を利用できません')
    expect(denied.diagnostics).toEqual([imported, retrieved, snippet].map(node_handle => ({ node_handle, issue: 'unavailable' })))
    for (const hidden of [sourceText, other, '別の本', displayNumber]) {
      expect(JSON.stringify(denied)).not.toContain(hidden)
    }
    const narrowResult = (await get(narrow.token, params)).result!
    expect(narrowResult.structuredContent.diagnostics).toEqual(denied.diagnostics)
    expect(JSON.stringify(narrowResult)).not.toContain(sourceText)
  })
})

test('v13 の文中参照と依存式を REST と MCP の展開と検索で照合する', async ({ page, client, library }) => {
  await seedLinkedInputs(page)
  const { token } = await issue(page, library.url, 'inline-references', bookTarget, true)
  const headers = bearer(token)
  const { handle } = await resolve(client, headers, { key: money.key })
  const path = documentPath(handle)
  const original = await client.get(path + '/export', { headers, params: { resolution: 'source' } })
  expect(await original.text()).not.toContain('合計は72です。')
  const params = { resolution: 'resolved' }
  const rest = await client.get(path + '/export', { headers, params })
  expectStatus(rest, 200)
  const md = await rest.text()
  expect(md).toContain('合計は72です。')
  expect(md).toContain('>73<')
  expect(md).not.toMatch(/cell_ref|Beryl/)
  const { rpc, call } = mcpCalls(client)
  const reply = await rpc<{ content: { text: string }[] }>(token, 'tools/call', {
    name: 'get_document', arguments: { ...params, handle },
  })
  expect(reply.result!.content[0].text).toBe(md)
  const annotated = await json<{ sources: { node_handle: string }[] }>(await client.get(path + '/export',
    { headers, params: { ...params, format: 'annotated' } }))
  expect(annotated.sources.map(s => s.node_handle)).toEqual(['inline0000A', 'lookup0000A'])
  for (const [query, keys] of [['72', ['inline0000A', 'lookup0000A']], ['73', ['result0000A']]] as const) {
    const data = { ...cellSearch, ...params, book: book.key, query }
    const result = await json<SearchResult>(await client.fetch(external + '/search', { method: 'QUERY', headers, data }))
    const viaMcp = await call<SearchResult>(token, 'search', data)
    for (const response of [result, viaMcp]) {
      const matches = response.node_hits.filter(hit => hit.document_key === money.key && hit.snippet === query)
      expect(matches.map(hit => hit.node_handle)).toEqual(expect.arrayContaining([...keys]))
    }
  }
})

test('v14 本文関数の改名・入力変更後も REST と MCP が原稿の領域と再計算した値を返す', async ({ page, client, library }) => {
  await replaceBody(page, money.key, bodyFunctionFixture())
  const { token } = await issue(page, library.url, 'body-functions', bookTarget, true)
  const headers = bearer(token)
  const { handle, revision } = await resolve(client, headers, { key: money.key })
  const path = documentPath(handle)
  const { rpc, call } = mcpCalls(client)
  const region = 'region0000A'
  const node = await json<{ outputs: { key: string; name: string }[] }>(await client.get(nodePath(path, region), { headers }))
  expect(node).toMatchObject({ type: 'inline_function', outputs: [{ key: 'output0000A', name: '合計年齢' }] })
  const params = { resolution: 'resolved' }
  const markdown = async () => {
    const rest = await client.get(path + '/export', { headers, params })
    expectStatus(rest, 200)
    const md = await rest.text()
    const reply = await rpc<{ content: { text: string }[] }>(token, 'tools/call', {
      name: 'get_document', arguments: { ...params, handle },
    })
    expect(reply.result!.content[0].text).toBe(md)
    expect(md).not.toMatch(/result\(|list_of|sum\(/)
    return md
  }
  expect(await markdown()).toContain('合計は72です。')
  node.outputs[0].name = '更新した合計'
  const change = { request_id: randomUUID(), base_revision: revision, operations: [
    { op: 'replace', target: region, node },
    { op: 'replace', target: 'Cell000010A', node: { type: 'text', text: '25' } },
  ] }
  const edit = async () => json<SaveReceipt>(await client.patch(path + '/nodes', { headers, data: change }))
  const saved = await edit()
  expect(await edit()).toEqual(saved)
  await library.restartContent()
  expect(await call(token, 'get_node', { handle, node: region, format: 'json' })).toEqual(node)
  const md = await markdown()
  for (const value of ['合計は73です。', '>74<', '75', 'Beryllium']) expect(md).toContain(value)
  for (const [query, target] of [
    ['更新した合計', region], ['73', region], ['74', 'totalCell0A'], ['75', 'region0001A'], ['Beryllium', 'region0001A'],
  ]) {
    const data = { ...cellSearch, book: book.key, query, ...(query === '更新した合計' ? {} : params) }
    const rest = await json<SearchResult>(await client.fetch(external + '/search', { method: 'QUERY', headers, data }))
    const mcp = await call<SearchResult>(token, 'search', data)
    for (const response of [rest, mcp]) {
      expect(response.node_hits).toContainEqual(expect.objectContaining({
        document_key: money.key, node_handle: target, snippet: query,
      }))
    }
  }
})

const batchPath = external + '/document-exports'

test('サーバー既定OFFでは一括出力だけを拒否する', async ({ page, library, client }) => {
  const origin = library.url
  const pat = await json<IssuedToken>(await page.request.post(origin + tokens, {
    headers: mutationHeaders(origin),
    data: { name: 'off', target: bookTarget, read: true, write: false, batch_export: true },
  }), 201)
  const headers = bearer(pat.token)
  const { handle } = await resolve(client, headers, { key: book.key })
  expectStatus(await client.get(documentPath(handle) + '/export', { headers }), 200)
  expectStatus(await client.fetch(batchPath, { method: 'QUERY', headers, data: { root_handle: handle } }), 403)
  expectStatus(await page.request.fetch(origin + api + '/document-exports', {
    method: 'QUERY', headers: mutationHeaders(origin), data: { root: book.key },
  }), 403)
  const list = await mcpCalls(client).rpc<{ tools: { name: string }[] }>(pat.token, 'tools/list')
  expect(list.result!.tools.map(t => t.name)).not.toContain('get_documents')
})

test.describe('文書の一括取得', () => {
  test.use({ batchExport: true })

  test('狭い委任で参照先を展開せず、対象外の文書を含む一括取得は全体を拒否する', async ({ page, client, library }) => {
    const origin = library.url
    const workshop = (await snapshot(page, book.key)).entry.workshop!
    const other = await createEmptyBook(page, origin, workshop)
    const { imported, retrieved, snippet } = await seedReferences(page, other)
    const grant = (target: Target) => page.request.post(origin + tokens, {
      headers: mutationHeaders(origin),
      data: { name: 'export-' + target.kind, target, read: true, write: false, batch_export: true },
    }).then(response => json<IssuedToken>(response, 201))
    const wide = await grant({ kind: 'workshop', key: workshop })
    const narrow = await grant(bookTarget)
    const find = async (key: string) => (await resolve(client, bearer(wide.token), { key })).handle
    const handle = await find(money.key), outside = await find(other)
    const read = (pat: IssuedToken, data: object) =>
      client.fetch(batchPath, { method: 'QUERY', headers: bearer(pat.token), data })
    const { rpc } = mcpCalls(client)
    const invoke = (data: object) => rpc<ToolReply<{ documents: object[] }>>(narrow.token, 'tools/call', {
      name: 'get_documents', arguments: data,
    })
    const selection = { handles: [handle] }
    const expanded = await json<{ documents: { markdown: string }[] }>(await read(wide, selection))
    expect(expanded.documents[0].markdown).toContain(sourceText)
    const limited = await json<{ documents: { diagnostics: object[] }[] }>(await read(narrow, selection))
    const warnings = [imported, retrieved, snippet].map(node_handle => ({ node_handle, issue: 'unavailable' }))
    expect(limited.documents[0].diagnostics).toEqual(warnings)
    const reply = await invoke(selection)
    expect(reply.result?.structuredContent.documents).toEqual([expect.objectContaining({ diagnostics: warnings })])
    for (const hidden of [other, sourceText, displayNumber, '別の本']) {
      expect(JSON.stringify([limited, reply])).not.toContain(hidden)
    }
    for (const resolution of ['resolved', 'source']) {
      const mixed = { handles: [handle, outside], resolution }
      const denied = await json<{ error: string }>(await read(narrow, mixed), 404)
      expect(denied).not.toHaveProperty('documents')
      const failure = (await invoke(mixed)).result!
      expect(failure.isError).toBe(true)
      expect(failure).not.toHaveProperty('structuredContent')
      expect(JSON.stringify([denied, failure])).not.toContain(money.title)
    }
  })

  test('Web・REST・MCP で解決指定の型と一括出力の件数上限を検査する', async ({ page, client, library }) => {
    const origin = library.url
    const pat = await json<IssuedToken>(await page.request.post(origin + tokens, {
      headers: mutationHeaders(origin),
      data: { name: 'export-mode', target: bookTarget, read: true, write: false, batch_export: true },
    }), 201)
    const headers = bearer(pat.token)
    const { handle } = await resolve(client, headers, { key: money.key })
    const { rpc } = mcpCalls(client)
    async function reject(keys: string[], handles: string[], options: object, status: number) {
      const data = { handles, ...options }
      const rest = await client.fetch(batchPath, { method: 'QUERY', headers, data })
      const web = await page.request.fetch(origin + api + '/document-exports', {
        method: 'QUERY', headers: mutationHeaders(origin), data: { keys, ...options },
      })
      const reply = await rpc(pat.token, 'tools/call', { name: 'get_documents', arguments: data })
      expect([web.status(), rest.status(), reply.error?.code]).toEqual([status, status, -32602])
    }
    for (const resolution of [{ source: null }, { resolved: null }, null]) {
      await reject([money.key], [handle], { resolution }, 400)
    }
    const handles = Array.from({ length: 257 }, (_, i) => String(i).padStart(10, '0') + 'A')
    await reject(handles.map(() => randomUUID()), handles, {}, 413)
  })

  test('PATの切替、順序、単独との一致、原文、診断をRESTとMCPで照合する', async ({ page, library, client }) => {
    const origin = library.url
    const { source } = await seedLinkedInputs(page)
    const pat = await issue(page, origin, 'batch-read', bookTarget)
    const headers = bearer(pat.token)
    const find = async (key: string) => (await resolve(client, headers, { key })).handle
    const first = await find(money.key), second = await find(life.key), root = await find(book.key)
    const change = async (enabled: boolean) => {
      expectStatus(await page.request.patch(origin + tokens + '/' + pat.id, {
        headers: mutationHeaders(origin), data: { batch_export: enabled },
      }), 204)
    }
    type Row = { key: string; markdown: string; source?: EditableBody; diagnostics: { issue: string }[] }
    type Result = { documents: Row[]; resolution: string }
    type Reply = ToolReply<Result> & { content: { text: string }[] }
    const { rpc } = mcpCalls(client)
    const read = (data: object) => client.fetch(batchPath, { method: 'QUERY', headers, data })
    const mcpRead = (data: object) => rpc<Reply>(pat.token, 'tools/call', { name: 'get_documents', arguments: data })
    const selection = { handles: [first, second] }
    expectStatus(await read(selection), 403)
    await change(true)
    const tree = await json<Result>(await read({ root_handle: root }))
    expect(tree.documents[0].key).toBe(book.key)
    expect(tree.documents.map(d => d.key)).toEqual(expect.arrayContaining([money.key, life.key]))
    const batch = await json<Result>(await read(selection))
    expect(batch.resolution).toBe('resolved')
    expect(batch.documents.map(d => d.key)).toEqual([money.key, life.key])
    expect(batch.documents[0].markdown).toContain('合計は72です。')
    expect(batch.documents[0].markdown).toContain('>73<')
    const reply = (await mcpRead(selection)).result!
    for (const [i, handle] of selection.handles.entries()) {
      const one = await client.get(documentPath(handle) + '/export', { headers })
      expectStatus(one, 200)
      expect(batch.documents[i].markdown).toBe(await one.text())
      expect(reply.content[i].text).toBe(batch.documents[i].markdown)
      expect(reply.structuredContent.documents[i].key).toBe(batch.documents[i].key)
      expect(batch.documents[i]).not.toHaveProperty('source')
      expect(reply.structuredContent.documents[i]).not.toHaveProperty('markdown')
    }
    const raw = { ...selection, resolution: 'source' }
    const original = await json<Result>(await read(raw))
    expect(original.documents[0].markdown).toContain('輸入')
    expect(original.documents[0].markdown).toContain('cell')
    expect(original.documents[1].source).toMatchObject({ ...source })
    expect((await mcpRead(raw)).result!.structuredContent.documents[0].source).toEqual(original.documents[0].source)
    await replaceBody(page, life.key, { ...source, metadata: { exports: [] } })
    const warning = await json<Result>(await read(selection))
    expect(warning.documents[0].diagnostics.map(d => d.issue)).toContain('missing_export')
    const strict = { ...selection, strict: true }
    const error = await json<{ diagnostics: { key: string }[] }>(await read(strict), 422)
    expect(error.diagnostics[0].key).toBe(money.key)
    expect((await mcpRead(strict)).result!.isError).toBe(true)
    await change(false)
    expectStatus(await read(raw), 403)
    expect((await mcpRead(selection)).result!.isError).toBe(true)
    expectStatus(await client.get(documentPath(first) + '/export', { headers }), 200)
  })
})

test.describe('式への直接入力', () => {
  test.use({ batchExport: true })
  test('別文書の出力を再計算し、REST・MCPの単独取得と一括取得、展開検索、入力失効を照合する', async ({ page, client, library }) => {
    const { source, reader } = await seedDirectInputs(page)
    const origin = library.url
    const pat = await json<IssuedToken>(await page.request.post(origin + tokens, {
      headers: mutationHeaders(origin),
      data: { name: 'direct-inputs', target: bookTarget, read: true, write: false, batch_export: true },
    }), 201)
    const headers = bearer(pat.token)
    const { handle } = await resolve(client, headers, { key: money.key })
    const { rpc, call } = mcpCalls(client)
    type Batch = { documents: { markdown: string; source?: EditableBody; diagnostics: object[] }[] }
    const readBatch = async (resolution: 'source' | 'resolved') => (await json<Batch>(await client.fetch(batchPath, {
      method: 'QUERY', headers, data: { handles: [handle], resolution },
    }))).documents[0]
    const original = await readBatch('source')
    expect(original.source).toEqual(reader)
    expect(original.markdown).not.toContain('Beryllium')
    for (const query of ['73', '74']) {
      if (query === '74') {
        const table = source['doc-root'].children[2]
        if (table.type !== 'table') throw new Error('人物表')
        const cell = table.body.rows[1].cols[1] as TableCell<true>
        const bold = cell.children[0]
        if (bold.type !== 'strong' || bold.children[0].type !== 'text') throw new Error('年齢')
        bold.children[0].text = '25'
        await replaceBody(page, life.key, source)
      }
      const single = await client.get(documentPath(handle) + '/export', { headers })
      expectStatus(single, 200)
      const row = await readBatch('resolved')
      expect(row.markdown).toBe(await single.text())
      expect(row.markdown).toContain('加算後は' + query + 'です。')
      expect(row.markdown).toContain('Beryllium')
      const response = await rpc<{ content: { text: string }[] }>(pat.token, 'tools/call', {
        name: 'get_documents', arguments: { handles: [handle] },
      })
      expect(response.result!.content[0].text).toBe(row.markdown)
      const data = { ...cellSearch, resolution: 'resolved', book: book.key, query }
      const rest = await json<SearchResult>(await client.fetch(external + '/search', { method: 'QUERY', headers, data }))
      const mcp = await call<SearchResult>(pat.token, 'search', data)
      for (const result of [rest, mcp]) {
        expect(result.node_hits).toContainEqual(expect.objectContaining({ document_key: money.key, node_handle: 'region0000A', snippet: query }))
      }
    }
    await replaceBody(page, life.key, { ...source, metadata: { exports: [] } })
    const revoked = await readBatch('resolved')
    expect(revoked.diagnostics).toContainEqual({ node_handle: 'output0000A', issue: 'missing_export' })
    expect(revoked.markdown).not.toContain('加算後は74です。')
    expect(revoked.markdown).toContain('Beryllium')
  })
})
