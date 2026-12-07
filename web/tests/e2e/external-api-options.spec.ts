import { expect, type Page } from '@playwright/test'
import { account, button, chooseAccountAction, heading, userOptions } from './auth-helpers.ts'
import { book, owner, read, test } from './editor-library.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

const patPath = '/api/v1/auth/api-tokens'
const externalPath = '/api/v1/external'
const token = 'sarc_pat_ui_fixture'
const expiresAt = 2_000_000_000

async function openExternalOptions(page: Page) {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  await button(options, '外部API').click()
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
  const issue = button(options, 'トークンを発行')
  const name = options.getByLabel('トークン名', { exact: true })
  const targetKind = options.getByLabel('対象の種類', { exact: true })
  const selectWorkshop = options.getByLabel('Workshop', { exact: true })
  const selectBook = options.getByLabel('Book', { exact: true })
  const secret = options.getByRole('group', { name: '発行したトークン' })
  const bearer = options.getByLabel('Bearer トークン', { exact: true })
  await expect(issue).toBeDisabled()
  await name.fill('連携ツール')
  await selectWorkshop.selectOption({ label: `${tree.workshop.title}（${tree.workshop.id}）` })
  await selectBook.selectOption({ label: `${book.title}（${book.id}）` })
  await options.getByRole('checkbox', { name: '読み取り' }).uncheck()
  await expect(issue).toBeDisabled()
  await options.getByRole('checkbox', { name: '書き込み' }).check()
  await issue.click()
  await expect(secret.getByText(token, { exact: true })).toBeVisible()
  await expect(secret.locator('time')).toHaveAttribute('datetime', new Date(expiresAt * 1000).toISOString())
  await button(secret, 'コピー').click()
  await expect(options.getByText('トークンをコピーしました。')).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(token)
  await button(secret, '検証に使う').click()
  await expect(bearer).toHaveValue(token)
  await button(secret, '表示を閉じる').click()
  await expect(secret).toHaveCount(0)
  await expect(options.getByText('Book · ' + book.title, { exact: true })).toBeVisible()
  expect(calls[0]).toEqual({
    method: 'POST', csrf: '1', origin: library.url,
    data: { name: '連携ツール', target: { kind: 'book', key: book.key }, read: false, write: true },
  })

  await targetKind.selectOption('workshop')
  await expect(selectBook).toHaveCount(0)
  await name.fill('Workshop の閲覧')
  await options.getByRole('checkbox', { name: '書き込み' }).uncheck()
  await options.getByRole('checkbox', { name: '読み取り' }).check()
  await issue.click()
  await expect(secret).toBeVisible()
  expect(calls[1].data).toEqual({ name: 'Workshop の閲覧', target: { kind: 'workshop', key: workshopKey }, read: true, write: false })
  await expect(options.getByText('Workshop · ' + tree.workshop.title, { exact: true })).toBeVisible()

  page.once('dialog', dialog => dialog.dismiss())
  const revoke = button(options, '連携ツールを失効')
  await revoke.click()
  expect(calls).toHaveLength(2)
  page.once('dialog', dialog => dialog.accept())
  await revoke.click()
  await expect(options.getByText('トークンを失効しました。')).toBeVisible()
  await expect(revoke).toHaveCount(0)
  await expect(bearer).toHaveValue('')
  expect(calls[2]).toEqual({ method: 'DELETE', csrf: '1', origin: library.url, data: null })

  await button(options, 'プロフィール').click()
  await button(options, '外部API').click()
  await expect(secret).toHaveCount(0)
  await expect(bearer).toHaveValue('')
  await expect(options.getByText('Workshop の閲覧', { exact: true })).toBeVisible()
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

test('公開 API の検索からノード編集まで Bearer で検証し、HTML はソースとして表示する', async ({ page, library }) => {
  const records: { path: string; method: string; authorization: string | undefined; cookie: string | undefined; body: unknown }[] = []
  const document = externalPath + '/documents/sample-handle'
  const malicious = '<img src=x onerror="window.untrustedRan=true">'
  await page.route(library.url + patPath, route => route.fulfill({ json: { tokens: [] } }))
  await page.route(library.url + externalPath + '/**', async route => {
    const request = route.request()
    const { pathname, search } = new URL(request.url())
    const { authorization, cookie } = await request.allHeaders()
    records.push({ path: pathname + search, method: request.method(), authorization, cookie, body: request.postDataJSON() })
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
      default: return route.fulfill({ status: 404 })
    }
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
  await send.click()
  await expect(result.locator('pre')).toHaveText(malicious + '…')
  await expect(result.locator('img')).toHaveCount(0)
  expect(records.at(-1)!.path).toBe(document + '/export?format=html&part=node&node=example_node')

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
  expect(records.every(record => record.authorization === 'Bearer ' + token && !record.cookie)).toBe(true)

  await button(options, '閉じる').click()
  const reopened = await openExternalOptions(page)
  await expect(reopened.getByLabel('Bearer トークン')).toHaveValue('')
  await expect(reopened.getByRole('group', { name: 'HTTP 応答' })).toHaveCount(0)
})

test('HTTP 検証で文書を作成・更新し、ハンドルと周辺関係から読み直す', async ({ page, library }) => {
  const issued = await page.request.post(library.url + patPath, {
    headers: { Origin: library.url, 'X-SousARC-CSRF': '1' },
    data: { name: 'HTTP 検証用', target: { kind: 'book', key: book.key }, read: true, write: true },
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
  await options.getByLabel('Bearer トークン').fill((await issued.json()).token)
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

test('OAuth の接続を個別に確認して解除し、終了済みの接続と取得エラーから復帰する', async ({ page, library }) => {
  const path = '/api/v1/auth/oauth-grants'
  const client = 'https://client.example.org/metadata.json'
  const resource = library.url + externalPath
  const id = '019a8123-82bf-71a6-b604-eee850612a22'
  const staleId = '019a8123-82bf-71a6-b604-eee850612a23'
  const grants = [id, staleId].map(id => ({
    id, client_id: client, target: { kind: 'book', key: book.key },
    resource, read: true, write: id !== staleId, expires_at: expiresAt,
  }))
  let firstGet = true
  const revoked: string[] = []
  await page.route(library.url + path, route => {
    if (firstGet) {
      firstGet = false
      return route.fulfill({ json: { grants: [{ ...grants[0], expires_at: 'invalid' }] } })
    }
    return route.fulfill({ json: { grants: grants.filter(grant => !revoked.includes(grant.id)) } })
  })
  await page.route(library.url + path + '/*', async route => {
    const request = route.request()
    const headers = await request.allHeaders()
    expect(request.method()).toBe('DELETE')
    expect(headers['x-sousarc-csrf']).toBe('1')
    expect(headers.origin).toBe(library.url)
    expect(request.postData()).toBeNull()
    const grantId = new URL(request.url()).pathname.split('/').at(-1)!
    revoked.push(grantId)
    return grantId === staleId
      ? route.fulfill({ status: 404, json: { error: 'not_found' } })
      : route.fulfill({ status: 204 })
  })

  const options = await openExternalOptions(page)
  const section = options.getByRole('region', { name: 'OAuth クライアントの接続' })
  await expect(section.getByRole('alert')).toContainText('接続一覧を取得できませんでした。')
  await button(section, '再取得').click()
  const rows = section.getByRole('listitem')
  await expect(rows).toHaveCount(2)
  const first = rows.filter({ hasText: '読み取り・書き込み' })
  await expect(first).toContainText(resource)
  await expect(first.locator('time')).toHaveAttribute('datetime', new Date(expiresAt * 1000).toISOString())
  const name = '接続を解除 ' + client + ' Book · ' + book.title
  const action = button(first, name)
  page.once('dialog', dialog => dialog.dismiss())
  await action.click()
  expect(revoked).toEqual([])
  page.once('dialog', dialog => dialog.accept())
  await action.click()
  await expect(section.getByText('接続を解除しました。')).toBeVisible()
  await expect(rows).toHaveCount(1)
  expect(revoked).toEqual([id])
  page.once('dialog', dialog => dialog.accept())
  await button(rows, name).click()
  await expect(section.getByText('この接続はすでに終了しています。')).toBeVisible()
  await expect(section.getByText('接続中の OAuth クライアントはありません。')).toBeVisible()
  await expect(button(options, 'トークンを発行')).toBeVisible()
  expect(revoked).toEqual([id, staleId])
})
