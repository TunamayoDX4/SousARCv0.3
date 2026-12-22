import { expect, type Page } from '@playwright/test'
import { account, button, chooseAccountAction, fillSecret, heading, userOptions } from './auth-helpers.ts'
import { book, editPath, money, owner, postDocument, read, snapshot, test } from './editor-library.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

const patPath = '/api/v1/auth/api-tokens'
const externalPath = '/api/v1/external'
const verifierChunk = '**/assets/ExternalApiVerifier-*'
const token = 'sarc_pat_ui_fixture'
const expiresAt = 2_000_000_000

async function openExternalOptions(page: Page) {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  await button(options, 'API設定').click()
  return options
}

test('PAT の範囲と権限を選び、発行時の表示とコピーから失効まで操作できる', async ({ page, library }) => {
  const { entry } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  const workshopKey = entry.workshop!
  const tree = await read(page, '/api/v1/workshops/' + workshopKey + '/tree', 'tree')
  const calls: { method: string; csrf: string | undefined; origin: string | undefined; data: unknown }[] = []
  let tokens: object[] = []
  await page.route(url => url.origin === library.url && (url.pathname === patPath || url.pathname.startsWith(patPath + '/')), async route => {
    const request = route.request()
    const method = request.method()
    if (method === 'GET') return route.fulfill({ json: { tokens } })
    const headers = await request.allHeaders()
    const data = request.postDataJSON()
    calls.push({ method, csrf: headers['x-sousarc-csrf'], origin: headers.origin, data })
    if (new URL(request.url()).pathname.endsWith('/token-a')) {
      tokens = tokens.filter(item => !('id' in item) || item.id !== 'token-a')
      return route.fulfill({ status: 204 })
    }
    const id = tokens.length ? 'token-b' : 'token-a'
    tokens.push({ id, ...data, expires_at: expiresAt })
    await route.fulfill({ status: 201, json: { id, token, expires_at: expiresAt } })
  })
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })

  const options = await openExternalOptions(page)
  await expect(options.getByLabel('トークン名')).toHaveCount(0)
  await button(options, '新規発行').click()
  const issue = button(options, 'トークンを発行')
  const name = options.getByLabel('トークン名', { exact: true })
  const targetKind = options.getByLabel('対象の種類', { exact: true })
  const selectWorkshop = options.getByLabel('Workshop', { exact: true })
  const selectBook = options.getByLabel('Book', { exact: true })
  const secret = options.getByRole('group', { name: '発行したトークン' })
  const bearer = options.getByLabel('Bearer トークン', { exact: true })
  const sessions = options.getByRole('checkbox', { name: '閲覧セッション', exact: true })
  const images = options.getByRole('checkbox', { name: '画像（原本・縮小版）' })
  await expect(issue).toBeDisabled()
  await expect(options.getByText(/サーバーで一括出力が無効/)).toBeVisible()
  await expect(options.getByRole('checkbox', { name: '一括出力' })).toBeDisabled()
  await selectWorkshop.selectOption({ label: `${tree.workshop.title}（${tree.workshop.id}）` })
  await selectBook.selectOption({ label: `${book.title}（${book.id}）` })
  await name.fill(' integration-tool')
  await expect(issue).toBeDisabled()
  await name.fill('連携ツール')
  await expect(issue).toBeDisabled()
  await name.fill('integration-tool')
  await expect(sessions).not.toBeChecked()
  await expect(images).not.toBeChecked()
  await images.check()
  await sessions.check()
  await options.getByRole('checkbox', { name: '読み取り' }).uncheck()
  await expect(images).toBeDisabled()
  await expect(images).not.toBeChecked()
  await expect(sessions).toBeDisabled()
  await expect(sessions).not.toBeChecked()
  await expect(issue).toBeDisabled()
  await options.getByRole('checkbox', { name: '書き込み' }).check()
  await issue.click()
  await expect(secret.getByText(token, { exact: true })).toBeVisible()
  await expect(secret).toBeFocused()
  await expect(secret.locator('time')).toHaveAttribute('datetime', new Date(expiresAt * 1000).toISOString())
  await button(secret, 'コピー').click()
  await expect(options.getByText('トークンをコピーしました。')).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(token)
  await button(secret, '検証に使う').click()
  await expect(bearer).toHaveValue(token)
  await expect(heading(page, 'API検証')).toBeFocused()
  await button(secret, '表示を閉じる').click()
  await expect(secret).toHaveCount(0)
  await expect(options.getByText('Book · ' + book.title, { exact: true })).toBeVisible()
  expect(calls[0]).toEqual({
    method: 'POST', csrf: '1', origin: library.url,
    data: { name: 'integration-tool', target: { kind: 'book', key: book.key }, read: false, write: true, sessions: false },
  })

  await targetKind.selectOption('workshop')
  await expect(selectBook).toHaveCount(0)
  await name.fill('workshop-reader')
  await options.getByRole('checkbox', { name: '書き込み' }).uncheck()
  await options.getByRole('checkbox', { name: '読み取り' }).check()
  await sessions.check()
  await expect(images).not.toBeChecked()
  await images.check()
  await issue.click()
  await expect(secret).toBeVisible()
  await expect(images).not.toBeChecked()
  expect(calls[1].data).toEqual({ name: 'workshop-reader', target: { kind: 'workshop', key: workshopKey }, read: true, write: false, sessions: true, images: true })
  await expect(options.getByText('読み取り・閲覧セッション・画像（原本・縮小版）', { exact: true })).toBeVisible()
  await expect(options.getByText('Workshop · ' + tree.workshop.title, { exact: true })).toBeVisible()

  page.once('dialog', dialog => dialog.dismiss())
  const revoke = button(options, 'integration-toolを失効')
  await revoke.click()
  expect(calls).toHaveLength(2)
  page.once('dialog', dialog => dialog.accept())
  await revoke.click()
  await expect(options.getByText('トークンを失効しました。')).toBeVisible()
  await expect(revoke).toHaveCount(0)
  await expect(bearer).toHaveValue('')
  expect(calls[2]).toEqual({ method: 'DELETE', csrf: '1', origin: library.url, data: null })

  await button(options, 'プロフィール設定').click()
  await button(options, 'API設定').click()
  await expect(secret).toHaveCount(0)
  await expect(bearer).toHaveValue('')
  await expect(options.getByText('workshop-reader', { exact: true })).toBeVisible()
  await expect(page.getByText(token, { exact: true })).toHaveCount(0)
})

test('PAT の前後のページを表示し、同じ Book の名前は一度だけ取得する', async ({ page, library }) => {
  const target = { kind: 'book', key: book.key }
  const row = { target, read: true, write: false, expires_at: expiresAt }
  const firstCursor = 'older&offset=25'
  const lastCursor = 'oldest'
  const cursors: (string | null)[] = []
  let bookRequests = 0
  let stale = false
  await page.route(url => url.origin === library.url && url.pathname === '/api/v1/document-header' && url.searchParams.get('key') === book.key, route => {
    bookRequests += 1
    return route.continue()
  })
  await page.route(url => url.origin === library.url && url.pathname === patPath, route => {
    const cursor = new URL(route.request().url()).searchParams.get('cursor')
    cursors.push(cursor)
    if (cursor && stale) return route.fulfill({ status: 409, json: { error: 'stale_cursor' } })
    if (cursor === firstCursor) return route.fulfill({ json: { tokens: [], next_cursor: lastCursor } })
    if (cursor === lastCursor) return route.fulfill({ json: { tokens: [{ ...row, id: 'oldest', name: '古い連携', expires_at: 1 }] } })
    return route.fulfill({ json: {
      tokens: [{ ...row, id: 'a', name: '連携 A' }, { ...row, id: 'b', name: '連携 B' }], next_cursor: firstCursor,
    } })
  })

  const options = await openExternalOptions(page)
  const navigation = options.getByRole('navigation', { name: 'トークン一覧のページ' })
  const previous = button(navigation, '前のページ')
  const next = button(navigation, '次のページ')
  await expect(options.getByText('Book · ' + book.title, { exact: true })).toHaveCount(2)
  expect(bookRequests).toBe(1)
  await expect(previous).toBeDisabled()
  await next.click()
  await expect(options.getByText('このページに表示できるトークンはありません。')).toBeVisible()
  await expect(navigation).toContainText('2 ページ目')
  await next.click()
  await expect(options.getByText('古い連携', { exact: true })).toBeVisible()
  await expect(options.getByText('（期限切れ）', { exact: false })).toBeVisible()
  await expect(next).toBeDisabled()
  expect(cursors).toEqual([null, firstCursor, lastCursor])
  await previous.click()
  await expect(options.getByText('このページに表示できるトークンはありません。')).toBeVisible()

  stale = true
  await next.click()
  await expect(options.getByRole('alert')).toContainText('新しいトークンが発行されました。')
  await button(options, '最初のページを再取得').click()
  await expect(options.getByText('連携 A', { exact: true })).toBeVisible()
  await expect(previous).toBeDisabled()
  expect(cursors).toEqual([null, firstCursor, lastCursor, firstCursor, lastCursor, null])
})

test('公開 API の検索、ノード編集、閲覧セッションを Bearer で検証する', async ({ page, library }) => {
  const records: { path: string; method: string; authorized: boolean; body: unknown }[] = []
  const document = externalPath + '/documents/sample-handle'
  const sessionCode = 'test-reader:session'
  const sessionsPath = externalPath + '/sessions'
  const sessionPath = sessionsPath + '/' + encodeURIComponent(sessionCode)
  const session = { session_code: sessionCode, revision: 0, current: null }
  const malicious = '<img src=x onerror="window.untrustedRan=true">'
  await page.route(library.url + patPath, route => route.fulfill({ json: { tokens: [] } }))
  await page.route(library.url + externalPath + '/**', async route => {
    const request = route.request()
    const { pathname, search } = new URL(request.url())
    const { authorization, cookie } = await request.allHeaders()
    records.push({ path: pathname + search, method: request.method(), authorized: authorization === 'Bearer ' + token && !cookie, body: request.postDataJSON() })
    switch (pathname) {
      case externalPath + '/search': return route.fulfill({ json: { hits: [{ document_handle: 'sample-handle' }], node_hits: [] } })
      case externalPath + '/handles': return route.fulfill({ json: { handle: 'sample-handle', revision: 'rev-123' } })
      case document + '/metadata': return route.fulfill({ json: { revision: 'rev-124' } })
      case document + '/nodes': return request.method() === 'PATCH'
        ? route.fulfill({ status: 409, json: { error: 'conflict' } })
        : route.fulfill({ json: { nodes: [{ key: 'example_node' }] } })
      case document + '/nodes/example_node': return route.fulfill({ json: { type: 'paragraph', key: 'example_node' } })
      case document + '/export': return route.fulfill({ body: malicious + token, contentType: 'text/html' })
      case document + '/node-reservations': return route.fulfill({ json: { temp_ids: ['reserved_node'] } })
      case sessionsPath: return route.fulfill({ status: 201, json: session })
      case sessionPath + '/cursor': return route.fulfill({ json: { ...session, revision: 1, current: { handle: 'sample-handle' } } })
      case sessionPath + '/current/index': return route.fulfill({
        body: '# 本文\n\n## 見出し', contentType: 'text/markdown',
        headers: { 'X-SousARC-Total': '51', 'X-SousARC-Next-Cursor': 'next-page' },
      })
      default: return route.fulfill({ status: 404 })
    }
  })
  await page.route(library.url + '/api/v1/mcp', async route => {
    const { id, method, params } = route.request().postDataJSON()
    const reply = (result: object) => route.fulfill({ json: { jsonrpc: '2.0', id, result } })
    if (method === 'initialize') return reply({ protocolVersion: '2025-11-25' })
    if (method === 'notifications/initialized') return route.fulfill({ status: 202 })
    if (method === 'tools/list') return reply({
      tools: [{ name: 'move_cursor', inputSchema: { type: 'object', properties: { session_code: { type: 'string' } } } }],
    })
    expect(params).toEqual({ name: 'move_cursor', arguments: { session_code: sessionCode, base_revision: 1, action: 'parent' } })
    return reply({
      structuredContent: { ...session, revision: 2 },
      content: [{ type: 'text', text: '# 現在地\n\n親の文書' }],
    })
  })

  const options = await openExternalOptions(page)
  await options.getByLabel('Bearer トークン').fill(token)
  const operation = options.getByLabel('操作', { exact: true })
  const payload = options.getByLabel('リクエスト本文（JSON）', { exact: true })
  const result = options.getByRole('group', { name: 'HTTP 応答' })
  const send = button(options, 'リクエストを送信')
  const search = { query: 'スプライト', context: { active_documents: [book.key] } }
  await payload.fill(JSON.stringify(search))
  await send.click()
  await expect(result).toContainText('sample-handle')
  expect(records[0]).toMatchObject({ method: 'QUERY', body: search })

  await operation.selectOption('resolve')
  await payload.fill(JSON.stringify({ key: book.key }))
  await send.click()
  await expect(result).toContainText('rev-123')
  await operation.selectOption('metadata')
  await expect(options.getByLabel('文書ハンドル')).toHaveValue('sample-handle')
  await send.click()
  await expect(result).toContainText('rev-124')
  await operation.selectOption('nodes')
  await options.getByLabel('見出し（任意）').fill('見出し & 詳細')
  await send.click()
  await expect(result).toContainText('example_node')
  expect(new URL(library.url + records.at(-1)!.path).searchParams.get('heading')).toBe('見出し & 詳細')
  await operation.selectOption('node')
  await options.getByLabel('ノードキー').fill('example_node')
  await send.click()
  await expect(result).toContainText('paragraph')

  await operation.selectOption('export')
  await options.getByLabel('形式', { exact: true }).selectOption('html')
  await options.getByLabel('出力範囲', { exact: true }).selectOption('node')
  const resolution = options.getByLabel('文書の参照')
  await expect(resolution.locator('option:checked')).toContainText('解決済み')
  await resolution.selectOption('source')
  await send.click()
  await expect(result.locator('pre')).toHaveText(malicious + '…')
  await expect(result.locator('img')).toHaveCount(0)
  expect(records.at(-1)!.path).toBe(document + '/export?format=html&part=node&resolution=source&node=example_node')

  await options.getByLabel('形式', { exact: true }).selectOption('json')
  await expect(resolution).toHaveCount(0)
  await operation.selectOption('section')
  await expect(resolution).toHaveCount(0)
  await options.getByLabel('形式', { exact: true }).selectOption('text')
  await resolution.selectOption('source')
  await expect(options.locator('.external-api-request-preview')).toContainText('format=text&resolution=source')

  await operation.selectOption('reserve')
  const reservation = { request_id: '11111111-2222-4333-8444-555555555555', count: 2 }
  await payload.fill(JSON.stringify(reservation))
  await button(options, '予約を送信').click()
  await expect(result).toContainText('reserved_node')
  expect(records.at(-1)!.body).toEqual(reservation)
  await operation.selectOption('edit')
  const edit = JSON.parse(await payload.inputValue())
  expect(edit.base_revision).toBe('rev-124')
  expect(edit.operations[0].node.key).toBe('reserved_node')
  expect(edit.operations[0].target).toBe('example_node')
  await payload.fill('{ invalid }')
  await button(options, '編集を送信').click()
  await expect(options.getByRole('alert')).toHaveText('リクエスト本文に JSON オブジェクトを入力してください。')
  expect(records.at(-1)!.path).toBe(document + '/node-reservations')
  edit.operations[0].node.children[0].text = '送信前に編集した本文'
  await payload.fill(JSON.stringify(edit))
  expect(records.at(-1)!.path).toBe(document + '/node-reservations')
  await button(options, '編集を送信').click()
  await expect(result).toContainText('HTTP 409')
  expect(records.at(-1)).toMatchObject({ path: document + '/nodes', method: 'PATCH', body: edit })

  await operation.selectOption('createSession')
  await send.click()
  await expect(result).toContainText('HTTP 201')
  await operation.selectOption('moveCursor')
  await expect(options.getByLabel('閲覧セッションコード', { exact: true })).toHaveValue(sessionCode)
  expect(JSON.parse(await payload.inputValue())).toEqual({ action: 'open', base_revision: 0, handle: 'sample-handle' })
  await send.click()
  await expect(result).toContainText('HTTP 200')
  expect(JSON.parse(await payload.inputValue()).base_revision).toBe(1)
  await operation.selectOption('sessionIndex')
  await options.getByLabel('形式', { exact: true }).selectOption('markdown')
  await send.click()
  await expect(result.locator('pre')).toHaveText('# 本文\n\n## 見出し', { useInnerText: true })
  await expect(result.getByText('next-page', { exact: true })).toBeVisible()
  expect(records.at(-1)).toMatchObject({ path: sessionPath + '/current/index?format=markdown', method: 'GET' })
  expect(records.every(record => record.authorized)).toBe(true)

  const protocols = options.getByLabel('検証方式', { exact: true })
  await protocols.selectOption('mcp')
  await button(options, 'ツール一覧を取得').click()
  const args = options.getByLabel('引数（JSON）')
  const example = JSON.parse(await args.inputValue())
  expect(example).toMatchObject({ session_code: sessionCode, base_revision: 1 })
  await args.fill(JSON.stringify({ session_code: example.session_code, base_revision: example.base_revision, action: 'parent' }))
  await button(options, 'ツールを実行').click()
  const mcpResult = options.getByRole('group', { name: 'MCP 応答' })
  await expect(mcpResult.getByLabel('ツールのテキスト出力')).toHaveText('# 現在地\n\n親の文書')
  await expect(mcpResult).toContainText('structuredContent')
  await protocols.selectOption('http')
  await operation.selectOption('moveCursor')
  await expect(options.getByLabel('閲覧セッションコード', { exact: true })).toHaveValue(sessionCode)
  expect(JSON.parse(await payload.inputValue()).base_revision).toBe(2)

  await button(options, '閉じる').click()
  const reopened = await openExternalOptions(page)
  await expect(reopened.getByLabel('Bearer トークン')).toHaveValue('')
  await expect(reopened.getByRole('group', { name: 'HTTP 応答' })).toHaveCount(0)
})

for (const engine of ['firefox', 'webkit', 'chromium'] as const) {
  test(`実際に発行した PAT で MCP のツール一覧と検索を検証する (${engine})`, async ({ page, library, playwright }) => {
    const { entry } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
    const storageState = await page.context().storageState()
    const browser = await playwright[engine].launch()
    try {
      const tab = await browser.newPage({ ignoreHTTPSErrors: true, storageState })
      await tab.goto(library.url)
      const options = await openExternalOptions(tab)
      await button(options, '新規発行').click()
      await options.getByLabel('トークン名', { exact: true }).fill('verifier-' + engine)
      await options.getByLabel('Workshop', { exact: true }).selectOption(entry.workshop!)
      await options.getByLabel('Book', { exact: true }).selectOption(book.key)
      const [issued] = await Promise.all([
        tab.waitForResponse(response => response.url() === library.url + patPath && response.request().method() === 'POST'),
        button(options, 'トークンを発行').click(),
      ])
      expect(issued.status()).toBe(201)
      const secret = options.getByRole('group', { name: '発行したトークン' })
      await button(secret, '検証に使う').click()

      const protocols = options.getByLabel('検証方式', { exact: true })
      const mcpResult = options.getByRole('group', { name: 'MCP 応答' })
      const query = JSON.stringify({ query: money.title, fields: ['title'], methods: { exact: 1 }, preprocess: 'identity' })
      await protocols.selectOption('mcp')
      await button(options, 'ツール一覧を取得').click()
      await expect(mcpResult.getByRole('status')).toHaveText('tools/list · HTTP 200')
      await options.getByLabel('ツール', { exact: true }).selectOption({ label: 'search' })
      await options.getByLabel('引数（JSON）', { exact: true }).fill(query)
      await button(options, 'ツールを実行').click()
      await expect(mcpResult.getByRole('status')).toHaveText('tools/call · HTTP 200')
      await expect(mcpResult.getByLabel('ツールのテキスト出力')).toContainText(money.title)

      await protocols.selectOption('http')
      await options.getByLabel('操作', { exact: true }).selectOption('search')
      await options.getByLabel('リクエスト本文（JSON）', { exact: true }).fill(query)
      await button(options, 'リクエストを送信').click()
      const httpResult = options.getByRole('group', { name: 'HTTP 応答' })
      await expect(httpResult.getByRole('status')).toHaveText('QUERY /api/v1/external/search · HTTP 200')
      await expect(httpResult.locator('pre')).toContainText(money.key)
    } finally {
      await browser.close()
    }
  })
}

test('HTTP 検証で文書を作成・更新し、ハンドルと周辺関係から読み直す', async ({ page, library }) => {
  const issued = await page.request.post(library.url + patPath, {
    headers: { Origin: library.url, 'X-SousARC-CSRF': '1' },
    data: { name: 'http-verifier', target: { kind: 'book', key: book.key }, read: true, write: true },
  })
  expect(issued.status()).toBe(201)
  const options = await openExternalOptions(page)
  const operation = options.getByLabel('操作', { exact: true })
  const payload = options.getByLabel('リクエスト本文（JSON）', { exact: true })
  const handle = options.getByLabel('文書ハンドル', { exact: true })
  const result = options.getByRole('group', { name: 'HTTP 応答' })
  const submit = async (status: number, label = 'リクエストを送信') => {
    const [response] = await Promise.all([
      page.waitForResponse(response => new URL(response.url()).pathname.startsWith(externalPath + '/')),
      button(options, label).click(),
    ])
    expect(response.status()).toBe(status)
    return response
  }

  await operation.selectOption('searchOptions')
  await submit(204)
  await expect(result).toContainText('Allow: QUERY, OPTIONS')
  await expect(result).toContainText('Accept-Query: application/json')
  await fillSecret(options, 'Bearer トークン', (await issued.json()).token)
  await operation.selectOption('resolve')
  await payload.fill(JSON.stringify({ key: book.key }))
  const parent = await (await submit(200)).json()
  await operation.selectOption('create')
  const create = JSON.parse(await payload.inputValue())
  expect(create.parent_handle).toBe(parent.handle)
  create.title = 'HTTP 検証のページ'
  await payload.fill(JSON.stringify(create))
  const created = await (await submit(200, '作成を送信')).json()

  await operation.selectOption('update')
  await expect(handle).toHaveValue(created.document_handle)
  const update = JSON.parse(await payload.inputValue())
  expect(update.base_revision).toBe(created.revision)
  update.title = '更新したページ'
  update.overview_markdown = '**検証用の概要**'
  update.links = [{ href: 'sarcdoc:' + book.key }]
  await payload.fill(JSON.stringify(update))
  const patched = await submit(200, '更新を送信')
  expect(patched.request().method()).toBe('PATCH')
  const revision = (await patched.json()).revision

  await operation.selectOption('handle')
  await expect(handle).toHaveValue(created.document_handle)
  const details = await (await submit(200)).json()
  expect(details.document).toMatchObject({ key: created.entry.key, title: update.title, revision })
  expect(details.document).not.toHaveProperty('description')
  await options.getByRole('checkbox', { name: 'Markdown概要' }).check()
  const withDescription = await (await submit(200)).json()
  expect(withDescription.document.description).toEqual({ format: 'markdown', text: update.overview_markdown })

  await operation.selectOption('relations')
  const relation = options.getByLabel('関係の種類')
  await relation.selectOption('outgoing_links')
  expect((await (await submit(200)).json()).items).toMatchObject([{ handle: parent.handle }])
  await handle.fill(parent.handle)
  await relation.selectOption('hierarchy')
  await options.getByLabel('取得件数（任意）').fill('1')
  const first = await (await submit(200)).json()
  expect(first.items).toHaveLength(1)
  expect(first.next_cursor).toBeTruthy()
  await options.getByLabel('カーソル（任意）').fill(first.next_cursor)
  const second = await (await submit(200)).json()
  expect(second.items).toHaveLength(1)
  expect(second.items[0].handle).not.toBe(first.items[0].handle)

  await options.getByLabel('カーソル（任意）').fill('')
  await options.getByLabel(/ホップ/).fill('2..=2')
  const deep = await submit(200)
  expect(new URL(deep.url()).searchParams.get('hops')).toBe('2..=2')
  expect(await deep.json()).toMatchObject({ ancestors: [], items: [{ hop: 2 }] })

  await operation.selectOption('section')
  await handle.fill(created.document_handle)
  await options.getByLabel('見出し', { exact: true }).fill('本文')
  await options.getByLabel('同名の節の出現順（任意）').fill('1')
  const section = await submit(200)
  expect(new URL(section.url()).searchParams.get('occurrence')).toBe('1')
  expect(await section.json()).toMatchObject({ type: 'section', heading: { title: '本文' } })

  await operation.selectOption('locatorSsdf')
  await options.getByLabel('文書の指定方法').selectOption('key')
  await options.getByLabel('文書UUID', { exact: true }).fill(created.entry.key)
  await options.getByLabel('文書種別（任意）').selectOption('page')
  await options.getByLabel('Book UUID（任意）').fill(book.key)
  const ssdf = await submit(200)
  expect(new URL(ssdf.url()).searchParams.get('book_key')).toBe(book.key)
  await expect(result.locator('pre')).toContainText('application/msgpack')
})

test('OAuth の同意ページへログイン後に戻る', async ({ page, library }) => {
  await chooseAccountAction(page, 'ログアウト')
  await expect(heading(page, 'ログイン')).toBeVisible()
  const destination = '/oauth/authorize?client_id=https%3A%2F%2Fapp.test%2Fmetadata&state=demo'
  await page.route('**/oauth/authorize?*', route => route.fulfill({ body: 'OAuth consent' }))
  await page.goto(library.url + '/?' + new URLSearchParams({ oauth_return: destination }))
  await account(page).getByLabel('利用者 ID', { exact: true }).fill(owner)
  await button(account(page), 'ログイン').click()
  await expect(page).toHaveURL(library.url + destination)
  await expect(page.getByText('OAuth consent')).toBeVisible()
})

const integrationsPath = '/api/v1/auth/integrations'
const firstId = '019a8123-82bf-71a6-b604-eee850612a22'
const secondId = '019a8123-82bf-71a6-b604-eee850612a23'
const target = { kind: 'book', key: book.key }
const grant = { id: firstId, target, read: true, write: false, expires_at: expiresAt }

async function openIntegrations(page: Page) {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  await button(options, '各種トークン・連携一覧').click()
  return options.getByRole('region', { name: '各種トークン・連携一覧', exact: true })
}

test('OAuth 接続の取得失敗を再試行し、詳細から終了済みの接続を解除する', async ({ page, library }) => {
  const oauth = { ...grant, kind: 'oauth', images: true, batch_export: true, name: '調査ツール', client_id: 'https://client.example.org/metadata.json', resource: library.url + externalPath }
  let revoked = false
  await page.route(library.url + integrationsPath, route => route.fulfill({ json: {
    items: revoked ? [] : [oauth], total: revoked ? 0 : 1, revision: 'first',
  } }))
  await page.route(library.url + integrationsPath, route => route.fulfill({ json: {
    items: [{ ...oauth, expires_at: 'invalid' }], total: 1, revision: 'first',
  } }), { times: 1 })
  await page.route(library.url + integrationsPath + '/oauth/' + firstId, route => route.fulfill({ json: oauth }))
  await page.route(library.url + integrationsPath + '/revoke', async route => {
    const request = route.request()
    expect(request.method()).toBe('POST')
    const headers = await request.allHeaders()
    expect(headers.origin).toBe(library.url)
    expect(headers['x-sousarc-csrf']).toBe('1')
    expect(request.postDataJSON()).toEqual({ items: [{ kind: 'oauth', id: firstId }] })
    revoked = true
    return route.fulfill({ json: { revoked: 0 } })
  })
  const section = await openIntegrations(page)
  await expect(section.getByRole('alert')).toContainText('連携一覧を取得できませんでした。')
  await button(section, '再取得').click()
  await expect(section.getByRole('listitem')).toContainText('HTTP リソース ' + oauth.resource)
  await section.getByRole('link', { name: '調査ツールの設定を開く' }).click()
  const detail = section.getByRole('region', { name: 'OAuth接続の詳細' })
  await expect(section.getByRole('listitem')).toContainText('読み取り・画像（原本・縮小版）')
  await expect(section.getByRole('listitem')).toContainText('一括出力（サーバーで無効）')
  await expect(detail).toContainText('documents:read と documents:batch-read')
  await expect(detail).toContainText('images:read')
  await expect(detail).toContainText(oauth.resource)
  await expect(detail).toContainText(oauth.client_id)
  await expect(detail.locator('time')).toHaveAttribute('datetime', new Date(expiresAt * 1000).toISOString())
  const action = button(detail, '接続を解除')
  page.once('dialog', dialog => dialog.dismiss())
  await action.click()
  expect(revoked).toBe(false)
  page.once('dialog', dialog => dialog.accept())
  await action.click()
  await expect(section.getByText('対象の連携はすでに終了しています。')).toBeVisible()
  await expect(section.getByText('有効なトークン・連携はありません。')).toBeVisible()
})

test('ページをまたいで選択した連携を失効し、全件失効の版が古い場合は再取得して確認し直す', async ({ page, library }) => {
  const pat = { ...grant, kind: 'pat', name: '先頭' }
  const delegation = { ...grant, id: secondId, kind: 'mcp_delegation', name: '検索の委任' }
  let revision = 'v1'
  let stale = true
  const requests: unknown[] = []
  await page.route(url => url.origin === library.url && url.pathname === integrationsPath, route => {
    const secondPage = new URL(route.request().url()).searchParams.has('cursor')
    return route.fulfill({ json: {
      items: secondPage ? [delegation] : [pat], next_cursor: secondPage ? null : 'p2', total: 26, revision,
    } })
  })
  await page.route(library.url + integrationsPath + '/mcp_delegation/' + secondId, route => route.fulfill({ json: delegation }))
  await page.route(library.url + integrationsPath + '/revoke', route => {
    const body = route.request().postDataJSON()
    requests.push(body)
    if (body.all && stale) {
      stale = false
      revision = 'v2'
      return route.fulfill({ status: 409, json: { error: 'stale_cursor' } })
    }
    return route.fulfill({ json: { revoked: body.all ? 26 : 2 } })
  })
  const section = await openIntegrations(page)
  await section.getByRole('checkbox', { name: '先頭', exact: true }).check()
  await button(section, '次のページ').click()
  await section.getByRole('checkbox', { name: '検索の委任', exact: true }).check()
  await section.getByRole('link', { name: '検索の委任の設定を開く' }).click()
  await expect(section.getByRole('region', { name: '検索専用の短期MCP委任の詳細' })).toContainText(secondId)
  await button(section, '前のページ').click()
  await expect(section.getByRole('checkbox', { name: '先頭', exact: true })).toBeChecked()
  await expect(section).toContainText('選択中 2件')
  page.once('dialog', dialog => dialog.accept())
  await button(section, '選択した連携を失効').click()
  await expect(section).toContainText('2件の連携を失効しました。')
  expect(requests).toEqual([{ items: [{ kind: 'pat', id: firstId }, { kind: 'mcp_delegation', id: secondId }] }])

  for (const version of ['v1', 'v2']) {
    page.once('dialog', async dialog => {
      expect(dialog.message()).toContain('26件')
      await dialog.accept()
    })
    await button(section, 'すべての連携を失効').click()
    if (version === 'v1') {
      await expect(section.getByRole('alert')).toContainText('連携一覧が更新されました。')
      await button(section, '最初のページを再取得').click()
    } else await expect(section).toContainText('26件の連携を失効しました。')
    expect(requests.at(-1)).toEqual({ all: true, revision: version })
  }
})

test('一覧の別ページにあるPATを直接開き、名前と権限を編集して再発行する', async ({ page, library }) => {
  const original = { ...grant, kind: 'pat', name: '元のPAT' }
  let replacement: typeof original & { replaces_id: string } | undefined
  await page.route(library.url + integrationsPath, route => route.fulfill({ json: { items: [original], total: 1, revision: 'r' } }))
  let retired = false
  await page.route(library.url + integrationsPath + '/pat/' + firstId, route => retired
    ? route.fulfill({ status: 404, json: { error: 'not_found' } }) : route.fulfill({ json: original }))
  await page.route(library.url + integrationsPath + '/pat/' + secondId, route => route.fulfill({ json: replacement }))
  await page.route(library.url + patPath + '/' + firstId, route => {
    expect(route.request().method()).toBe('DELETE')
    retired = true
    return route.fulfill({ status: 204 })
  })
  await page.route(library.url + patPath, route => {
    const request = route.request()
    if (request.method() === 'GET') return route.fulfill({ json: { tokens: replacement ? [replacement] : [], next_cursor: 'older' } })
    expect(request.postDataJSON()).toEqual({ name: 'replacement-pat', read: true, write: true, sessions: true, replaces_id: firstId, target })
    replacement = { ...original, ...request.postDataJSON(), id: secondId }
    return route.fulfill({ status: 201, json: { id: secondId, token, expires_at: expiresAt } })
  })
  await page.route(library.url + '/api/v1/auth/options', route => route.fulfill({ json: { email_delivery_enabled: false, api_verifier_protocols: [] } }))
  let requested = false
  await page.route(verifierChunk, route => {
    requested = true
    return route.continue()
  })
  await page.reload()
  const section = await openIntegrations(page)
  await section.getByRole('link', { name: '元のPATの設定を開く' }).click()
  const options = userOptions(page)
  await expect(options.getByRole('heading', { name: 'トークンごとの権限', exact: true })).toBeFocused()
  const detail = options.getByRole('region', { name: 'トークンごとの権限' })
  await expect(detail).toContainText(firstId)
  await button(detail, '同じ条件で再発行').click()
  const name = options.getByLabel('トークン名')
  await expect(name).toHaveValue(original.name)
  await expect(options.getByLabel('読み取り')).toBeChecked()
  await expect(options.getByLabel('書き込み')).not.toBeChecked()
  await expect(button(options, 'トークンを再発行')).toBeDisabled()
  await expect(options.getByLabel('閲覧セッション', { exact: true })).not.toBeChecked()
  await name.fill('replacement-pat')
  await options.getByLabel('書き込み').check()
  await options.getByLabel('閲覧セッション', { exact: true }).check()
  await button(options, 'トークンを再発行').click()
  await expect(options.getByText(token, { exact: true })).toBeVisible()
  await expect(options.getByRole('link', { name: firstId })).toBeVisible()
  await expect(button(options, '検証に使う')).toHaveCount(0)
  await expect(options.getByRole('heading', { name: 'API検証', exact: true })).toHaveCount(0)
  expect(requested).toBe(false)
  await button(options, '認証設定').click()
  await button(options, 'API設定').click()
  await expect(options.getByText(token, { exact: true })).toHaveCount(0)
  await options.getByRole('link', { name: 'replacement-patの設定を開く' }).click()
  const retireOld = button(detail, '旧トークンを失効')
  for (const accept of [false, true]) {
    page.once('dialog', async dialog => {
      expect(dialog.message()).toContain(original.name)
      expect(dialog.message()).toContain(firstId)
      if (accept) await dialog.accept()
      else await dialog.dismiss()
    })
    await retireOld.click()
    if (!accept) await expect(retireOld).toBeEnabled()
  }
  await expect(detail).toContainText('旧トークンは失効済みです。')
  expect(retired).toBe(true)
  await button(options, 'プロフィール設定').click()
  await button(options, 'API設定').click()
  await button(detail, '旧トークンを失効').click()
  await expect(options.getByText('このトークンはすでに失効しています。')).toBeVisible()
  await expect(detail).toContainText(secondId)
})

test('API検証の読み込み中に閉じて開き直し、発行したPATを検証欄に引き継ぐ', async ({ page, library }) => {
  await page.setViewportSize({ width: 1000, height: 540 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const release = Promise.withResolvers<void>()
  let requested = false
  await page.route(library.url + patPath, route => route.request().method() === 'GET'
    ? route.fulfill({ json: { tokens: [] } })
    : route.fulfill({ status: 201, json: { id: firstId, token, expires_at: expiresAt } }))
  await page.route(verifierChunk + '.js', async route => {
    requested = true
    await release.promise
    await route.continue()
  })
  const options = userOptions(page)
  const target = heading(page, 'API検証')
  const bearer = options.getByLabel('Bearer トークン')
  try {
    await page.reload()
    await chooseAccountAction(page, 'オプション')
    await expect(button(options, 'API検証')).toBeVisible()
    expect(requested).toBe(false)
    await button(options, 'API設定').click()
    await expect.poll(() => requested).toBe(true)
    await expect(options.getByText('API検証を読み込み中…')).toBeVisible()
    await button(options, '閉じる').click()
    await expect(options).toBeHidden()
    await openExternalOptions(page)
    await button(options, '新規発行').click()
    await options.getByLabel('トークン名').fill('pending-verifier')
    await options.getByLabel('対象の種類').selectOption('workshop')
    await options.getByLabel('Workshop', { exact: true }).selectOption({ index: 1 })
    await button(options, 'トークンを発行').click()
    await button(options, '検証に使う').click()
    await expect(target).toBeFocused()
    await expect(bearer).toHaveCount(0)
  } finally {
    release.resolve()
  }
  await expect(bearer).toHaveValue(token)
  await expect(target).toBeFocused()
  await expect(target).toBeInViewport()
  await expect(bearer).toBeInViewport()
})

for (const extension of ['js', 'css']) {
  test(`API検証の読み込み失敗を通知し、PATの入力を保ったまま再試行できる (${extension})`, async ({ page, library: _library }) => {
    const asset = verifierChunk + '.' + extension
    await page.route(asset, route => route.abort())
    const options = await openExternalOptions(page)
    const alert = options.getByRole('alert').filter({ hasText: 'API検証を読み込めませんでした。' })
    await expect(alert).toBeVisible()
    await button(options, '新規発行').click()
    const name = options.getByLabel('トークン名')
    await name.fill('retry-test')
    await page.unroute(asset)
    await button(alert, '再試行').click()
    await expect(options.getByLabel('Bearer トークン')).toBeEditable()
    await expect(options.locator('.external-api-verifier fieldset').first()).toHaveCSS('min-inline-size', '0px')
    await expect(alert).toHaveCount(0)
    await expect(name).toHaveValue('retry-test')
    await expect(heading(page, 'API検証')).toBeFocused()
  })
}

test('再接続でログイン状態が先に戻り、PATの入力を保ったまま最新の検証方式を表示する', async ({ page, library }) => {
  const release = Promise.withResolvers<void>()
  let requests = 0
  await page.route(library.url + '/api/v1/auth/me', route => route.fulfill({
    status: 502, json: { error: 'unavailable' },
  }), { times: 1 })
  await page.route(library.url + '/api/v1/auth/options', async route => {
    const initial = ++requests === 1
    if (!initial) await release.promise
    await route.fulfill({ json: { email_delivery_enabled: false, api_verifier_protocols: initial ? ['http'] : ['mcp'] } })
  })
  try {
    await page.reload()
    await button(account(page), '再接続').click()
    const options = await openExternalOptions(page)
    await expect(options.getByText('API検証の設定を取得しています。')).toBeVisible()
    await expect(button(options, 'API検証')).toHaveCount(0)
    await button(options, '新規発行').click()
    const name = options.getByLabel('トークン名', { exact: true })
    await name.fill('pending-options')
    release.resolve()
    const protocols = options.getByLabel('検証方式', { exact: true })
    await expect(protocols).toHaveValue('mcp')
    await expect(protocols.getByRole('option')).toHaveText(['MCP'])
    await expect(name).toHaveValue('pending-options')
    expect(requests).toBe(2)
  } finally {
    release.resolve()
  }
})

test('検証方式の取得失敗時にもPATを管理でき、再取得後にAPI検証を開ける', async ({ page, library }) => {
  await page.route(library.url + '/api/v1/auth/options', route => route.fulfill({ json: {
    email_delivery_enabled: false, api_verifier_protocols: ['http'],
  } }))
  await page.route(library.url + '/api/v1/auth/options', route => route.abort(), { times: 1 })
  await page.reload()
  const options = await openExternalOptions(page)
  await expect(options.getByRole('alert')).toContainText('API検証の設定を取得できませんでした。')
  await button(options, '新規発行').click()
  await expect(options.getByLabel('トークン名')).toBeEditable()
  await expect(button(options, 'API検証')).toHaveCount(0)
  await button(options, '設定を再取得').click()
  await button(options, 'API検証').click()
  await expect(options.getByRole('heading', { name: 'API検証', exact: true })).toBeFocused()
  await expect(options.getByLabel('Bearer トークン')).toBeEditable()
})

for (const engine of ['chromium', 'firefox', 'webkit'] as const) {
  test(`注釈付き文書の画像を HTTP と MCP で取得し、切替時にプレビューを破棄する (${engine})`, async ({ page, library, playwright }) => {
    const storageState = await page.context().storageState()
    const browser = await playwright[engine].launch()
    try {
      const tab = await browser.newPage({ ignoreHTTPSErrors: true, storageState })
      await tab.goto(library.url)
      await checkImagePreview(tab, library.url)
    } finally {
      await browser.close()
    }
  })
}

async function checkImagePreview(page: Page, url: string) {
  // A decoder may reuse a decoded image after its URL is revoked.
  const revoked = await page.evaluateHandle(() => {
    const urls = new Set<string>()
    const revoke = URL.revokeObjectURL
    URL.revokeObjectURL = url => {
      revoke.call(URL, url)
      urls.add(url)
    }
    return urls
  })
  const headers = { Origin: url, 'X-SousARC-CSRF': '1' }
  const bytes = await page.evaluate(async () => {
    const canvas = document.createElement('canvas')
    canvas.width = 3
    canvas.height = 2
    const png = await new Promise<Blob>(resolve => canvas.toBlob(blob => resolve(blob!)))
    return Array.from(new Uint8Array(await png.arrayBuffer()))
  })
  const uploaded = await page.request.post(url + '/api/v1/images', { headers, multipart: {
    request_id: crypto.randomUUID(), id: 'sample', display_name: '画像', description: '',
    file: { name: 'sample.png', mimeType: 'image/png', buffer: Buffer.from(bytes) },
  } })
  expect(uploaded.status()).toBe(201)
  const doc = await snapshot(page, money.key)
  const node = 'AAAAAAAAAAc'
  expect(await postDocument(page, editPath(money.key), 'update', {
    request_id: crypto.randomUUID(), base_revision: doc.revision,
    body: { schema_version: 10, 'doc-root': { ...doc.body!['doc-root'], children: [
      { type: 'image', key: node, image_key: (await uploaded.json()).key, viewer_enabled: true, alt: '検証用', element_description: '' },
    ] } },
  })).toBe(200)

  const issued = await page.request.post(url + patPath, { headers, data: {
    name: 'image-reader', target: { kind: 'book', key: book.key }, read: true, write: false, images: true,
  } })
  expect(issued.status()).toBe(201)
  const options = await openExternalOptions(page)
  const secret = (await issued.json()).token
  await fillSecret(options, 'Bearer トークン', secret)
  const operation = options.getByLabel('操作', { exact: true })
  const send = button(options, 'リクエストを送信')
  const http = options.getByRole('group', { name: 'HTTP 応答' })
  await operation.selectOption('resolve')
  await options.getByLabel('リクエスト本文（JSON）').fill(JSON.stringify({ key: money.key }))
  await send.click()
  await expect(http.getByRole('status')).toContainText('/handles · HTTP 200')
  await operation.selectOption('export')
  const format = options.getByLabel('形式', { exact: true })
  await options.getByLabel('出力範囲').selectOption('metadata')
  await format.selectOption('annotated')
  await expect(options.getByLabel('出力範囲')).toHaveValue('document')
  await options.getByLabel('画像情報').selectOption('links')
  await send.click()
  await expect(http.getByRole('status')).toContainText('images=links · HTTP 200')
  const { handle, revision, images } = JSON.parse(await http.locator('pre').innerText())
  expect(images[0].node_handle).toBe(node)
  await operation.selectOption('image')
  await options.getByLabel('画像のノードキー').fill(node)
  await options.getByLabel('文書の版').fill(revision)
  await options.getByLabel('画像の種類').selectOption('stored')
  await send.click()
  await expect(http.getByRole('status')).toHaveText('GET ' + images[0].stored_uri + ' · HTTP 200')
  const preview = options.getByRole('img', { name: '取得した画像' })
  async function previewUrl() {
    const { width, src } = await preview.evaluate(async (image: HTMLImageElement) => {
      await image.decode()
      return { width: image.naturalWidth, src: image.src }
    })
    expect(width).toBe(3)
    expect(src.startsWith('blob:')).toBe(true)
    expect(await revoked.evaluate((urls, src) => urls.has(src), src)).toBe(false)
    return src
  }
  async function expectRevoked(src: string) {
    await expect(preview).toHaveCount(0)
    expect(await revoked.evaluate((urls, src) => urls.has(src), src)).toBe(true)
  }
  const stored = await previewUrl()
  await options.getByLabel('検証方式').selectOption('mcp')
  await expectRevoked(stored)
  const result = options.getByRole('group', { name: 'MCP 応答' })
  await button(options, 'ツール一覧を取得').click()
  await button(options, 'resources/list').click()
  await expect(result.getByRole('status')).toHaveText('resources/list · HTTP 200')
  expect(JSON.parse(await result.locator('pre').innerText()).result.resources).toEqual([])
  const tool = options.getByLabel('ツール', { exact: true })
  const args = options.getByLabel('引数（JSON）')
  const call = button(options, 'ツールを実行')
  await tool.selectOption({ label: 'get_document' })
  await button(options, 'annotated の入力例を作成').click()
  await args.fill(JSON.stringify({ ...JSON.parse(await args.inputValue()), handle, expected_revision: revision }))
  await call.click()
  await expect(result.getByRole('status')).toHaveText('tools/call · HTTP 200')
  const annotated = JSON.parse(await result.locator('details pre').innerText()).result
  const uri = annotated.content.find((item: { type: string }) => item.type === 'resource_link').uri
  await options.getByLabel('リソース URI').fill(uri)
  await button(options, 'resources/read').click()
  await expect(result.getByRole('status')).toHaveText('resources/read · HTTP 200')
  const vision = await previewUrl()
  expect(JSON.parse(await result.locator('pre').innerText()).result.contents[0].blob === '…').toBe(true)
  await tool.selectOption({ label: 'asset_get' })
  await expectRevoked(vision)
  expect(JSON.parse(await args.inputValue())).toEqual({ uri, variant: 'vision' })
  await args.fill(JSON.stringify({ uri, variant: 'stored' }))
  await call.click()
  const asset = await previewUrl()
  expect(JSON.parse(await result.locator('pre').innerText()).result.content[0].data === '…').toBe(true)
  expect(await page.evaluate(secret => {
    const storage = JSON.stringify([localStorage, sessionStorage])
    return !storage.includes(secret) && !storage.includes('iVBORw0KGgo')
  }, secret)).toBe(true)
  await fillSecret(options, 'Bearer トークン', '')
  await expectRevoked(asset)
  await expect(result).toHaveCount(0)
  await expect(options.getByLabel('リソース URI')).toHaveCount(0)

  await fillSecret(options, 'Bearer トークン', secret)
  await button(options, 'ツール一覧を取得').click()
  await options.getByLabel('リソース URI').fill(uri)
  await button(options, 'resources/read').click()
  const finalPreview = await previewUrl()
  await button(options, '閉じる').click()
  await expectRevoked(finalPreview)
  await chooseAccountAction(page, 'ログアウト')
  await expect(heading(page, 'ログイン')).toBeVisible()
  expect((await page.locator('body').innerText()).includes(secret)).toBe(false)
}
