import { expect, type Page } from '@playwright/test'
import type { Integration, IntegrationPage, IssuedApiToken, VerifierProtocol } from '../../src/auth/api.ts'
import { button, chooseAccountAction, fillSecret, userOptions } from './auth-helpers.ts'
import { book, test } from './editor-library.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

const auth = '/api/v1/auth'
const integrations = auth + '/integrations'
const bookTarget = { kind: 'book', key: book.key }
const sessionHeaders = (origin: string) => ({ Origin: origin, 'X-SousARC-CSRF': '1' })

async function issue(page: Page, origin: string, name: string, replacesId?: string, sessions = false, images = false): Promise<IssuedApiToken> {
  const response = await page.request.post(origin + auth + '/api-tokens', {
    headers: sessionHeaders(origin),
    data: { name, target: bookTarget, read: true, write: !!replacesId, replaces_id: replacesId, sessions, images },
  })
  expect(response.status()).toBe(201)
  return response.json()
}

async function resolveBook(page: Page, origin: string, token: string) {
  return (await page.request.post(origin + '/api/v1/external/handles', {
    headers: { Authorization: 'Bearer ' + token }, data: { key: book.key },
  })).status()
}

async function pingMcp(page: Page, origin: string, token: string) {
  return (await page.request.post(origin + '/api/v1/mcp', {
    headers: { Authorization: 'Bearer ' + token }, data: { jsonrpc: '2.0', id: 1, method: 'ping' },
  })).status()
}

async function list(page: Page, origin: string, cursor?: string): Promise<IntegrationPage> {
  const response = await page.request.get(origin + integrations, { params: cursor ? { cursor } : {} })
  expect(response.status()).toBe(200)
  return response.json()
}

const configured: VerifierProtocol[][] = [['http'], ['mcp'], ['mcp', 'http'], []]
for (const protocols of configured) {
  test.describe('検証方式 ' + (protocols.join('・') || 'すべて無効'), () => {
    test.use({ verifierProtocols: [protocols, { scope: 'test' }] })

    test('TOMLの候補を表示し、公開APIはトークンで呼び出せる', async ({ page, library }) => {
      const { url } = library
      const options = await page.request.get(url + auth + '/options')
      expect((await options.json()).api_verifier_protocols).toEqual(protocols)
      await chooseAccountAction(page, 'オプション')
      const panel = userOptions(page)
      await button(panel, 'API設定').click()
      const mode = panel.getByRole('combobox', { name: '検証方式' })
      if (protocols.length) {
        await button(panel, 'API検証').click()
        await expect(mode).toHaveValue(protocols[0])
        expect(await mode.locator('option').evaluateAll(rows => rows.map(row => (row as HTMLOptionElement).value))).toEqual(protocols)
      } else {
        await expect(button(panel, 'API検証')).toHaveCount(0)
        await expect(mode).toHaveCount(0)
      }
      const receipt = await issue(page, url, 'external-client')
      expect(await resolveBook(page, url, receipt.token)).toBe(200)
      expect(await pingMcp(page, url, receipt.token)).toBe(200)
    })
  })
}

test('MCP検証でトークンに対応するツールを取得し、編集した引数で実行する', async ({ page, library }) => {
  const { url } = library
  const pat = await issue(page, url, 'verifier')
  const short = await page.request.post(url + '/api/v1/search/delegations', {
    headers: sessionHeaders(url), data: { book: book.key },
  })
  expect(short.status()).toBe(201)
  const delegation = (await short.json()).token
  await chooseAccountAction(page, 'オプション')
  const panel = userOptions(page)
  await button(panel, 'API設定').click()
  await button(panel, 'API検証').click()
  await panel.getByLabel('検証方式').selectOption('mcp')
  const bearer = panel.getByLabel('Bearer トークン')
  const tool = panel.getByLabel('ツール', { exact: true })
  const load = button(panel, 'ツール一覧を取得')
  const invoke = button(panel, 'ツールを実行')
  await fillSecret(panel, 'Bearer トークン', pat.token)
  await load.click()
  await tool.selectOption({ label: 'resolve_document' })
  await expect(panel.getByText('この接続では画像リソースを利用できません。')).toBeVisible()
  await expect(button(panel, 'resources/list')).toHaveCount(0)
  await expect(tool.locator('option').filter({ hasText: 'asset_get' })).toHaveCount(0)
  await expect(tool.getByRole('option', { name: 'get_documents', exact: true })).toHaveCount(0)
  await panel.getByLabel('引数（JSON）').fill(JSON.stringify({ key: book.key }))
  const response = page.waitForResponse(res => res.url() === url + '/api/v1/mcp' && res.request().postDataJSON()?.method === 'tools/call')
  await invoke.click()
  const call = await response
  expect(call.status()).toBe(200)
  expect(call.request().postDataJSON().params).toEqual({ name: 'resolve_document', arguments: { key: book.key } })
  const headers = await call.request().allHeaders()
  expect(headers.cookie).toBeUndefined()
  expect(headers['mcp-protocol-version']).toBeTruthy()
  await expect(panel.getByRole('group', { name: 'MCP 応答' })).toContainText('structuredContent')
  await fillSecret(panel, 'Bearer トークン', delegation)
  await expect(tool).toHaveCount(0)
  await load.click()
  await expect(tool.locator('option')).toHaveCount(1)
  await expect(panel.getByLabel('リソース URI')).toHaveCount(0)
  await expect(tool.locator('option:checked')).toHaveText('search')
  await panel.getByLabel('引数（JSON）').fill('{"query":"スプライト"}')
  await invoke.click()
  await expect(panel.getByRole('group', { name: 'MCP 応答' })).toContainText('hits')
  await button(panel, 'プロフィール設定').click()
  await button(panel, 'API設定').click()
  expect((await bearer.inputValue()).length).toBe(0)
})

test('PATの権限を再発行画面で変更し、移行後に旧トークンだけを失効する', async ({ page, library }) => {
  const { url } = library
  const old = await issue(page, url, 'reader-app', undefined, true, true)
  // A stored permission may survive a restart with batch exports disabled.
  const granted = await page.request.patch(url + auth + '/api-tokens/' + old.id, {
    headers: sessionHeaders(url), data: { batch_export: true },
  })
  expect(granted.status()).toBe(204)
  await chooseAccountAction(page, 'オプション')
  const panel = userOptions(page)
  await button(panel, '各種トークン・連携一覧').click()
  await panel.getByRole('link', { name: 'reader-appの設定を開く' }).click()
  const detail = panel.getByRole('region', { name: 'トークンごとの権限' })
  await expect(detail).toContainText('一括出力（サーバーで無効）')
  await button(detail, '一括出力の許可を解除').click()
  await expect(button(detail, '一括出力を許可')).toBeDisabled()
  await fillSecret(panel, 'Bearer トークン', old.token)
  await button(detail, '同じ条件で再発行').click()
  await expect(panel.getByLabel('画像（原本・縮小版）')).toBeChecked()
  await expect(panel.getByLabel('トークン名')).toHaveValue('reader-app')
  await expect(panel.getByLabel('閲覧セッション', { exact: true })).toBeChecked()
  await panel.getByLabel('トークン名').fill('editor-app')
  await panel.getByLabel('書き込み').check()
  const issuing = page.waitForResponse(res => res.url() === url + auth + '/api-tokens' && res.request().method() === 'POST')
  await button(panel, 'トークンを再発行').click()
  const issued = await issuing
  expect(issued.status()).toBe(201)
  const replacement: IssuedApiToken = await issued.json()
  await expect.poll(async () => (await panel.getByLabel('Bearer トークン').inputValue()).length).toBe(0)
  expect(await resolveBook(page, url, old.token)).toBe(200)
  expect(await resolveBook(page, url, replacement.token)).toBe(200)
  const receipt = panel.getByRole('group', { name: '発行したトークン' })
  await receipt.getByRole('link', { name: '発行したトークンの設定を開く' }).click()
  await expect(detail).toContainText('読み取り・書き込み・閲覧セッション・画像（原本・縮小版）')
  await expect(detail).toContainText(old.id)
  page.once('dialog', dialog => dialog.accept())
  await button(detail, '旧トークンを失効').click()
  await expect(detail).toContainText('旧トークンは失効済みです。')
  expect(await resolveBook(page, url, old.token)).toBe(401)
  expect(await resolveBook(page, url, replacement.token)).toBe(200)
})

test('複数ページにあるPATと短期MCPの選択・全件失効を公開入口で確認する', async ({ page, library }) => {
  const { url } = library
  const old = await issue(page, url, 'before-migration')
  const replacement = await issue(page, url, 'after-migration', old.id)
  const detail = await page.request.get(url + integrations + '/pat/' + replacement.id)
  expect(await detail.json()).toMatchObject({ id: replacement.id, kind: 'pat', replaces_id: old.id, read: true, write: true })
  const grant = await page.request.post(url + '/api/v1/search/delegations', {
    headers: sessionHeaders(url), data: { book: book.key },
  })
  expect(grant.status()).toBe(201)
  const delegated = (await grant.json()).token
  expect(await pingMcp(page, url, delegated)).toBe(200)
  for (let n = 1; n <= 24; n++) await issue(page, url, 'connection-' + n)
  const first = await list(page, url)
  expect(first.total).toBe(27)
  expect(first.items).toHaveLength(25)
  expect(first.next_cursor).toBeTruthy()
  const last = await list(page, url, first.next_cursor!)
  const rows: Integration[] = [...first.items, ...last.items]
  expect(new Set(rows.map(row => row.id)).size).toBe(27)
  expect(JSON.stringify(rows).includes(delegated)).toBe(false)
  const short = rows.find(row => row.kind === 'mcp_delegation')!
  expect(short.target).toEqual(bookTarget)
  const revoke = (data: object) => page.request.post(url + integrations + '/revoke', { headers: sessionHeaders(url), data })
  const selected = await revoke({ items: [{ kind: 'pat', id: old.id }, { kind: short.kind, id: short.id }] })
  expect(selected.status()).toBe(200)
  expect(await selected.json()).toEqual({ revoked: 2 })
  expect(await resolveBook(page, url, old.token)).toBe(401)
  expect(await pingMcp(page, url, delegated)).toBe(401)
  expect(await resolveBook(page, url, replacement.token)).toBe(200)

  const seen = await list(page, url)
  const late = await issue(page, url, 'issued-during-review')
  const stale = await revoke({ all: true, revision: seen.revision })
  expect(stale.status()).toBe(409)
  expect(await stale.json()).toMatchObject({ error: 'stale_cursor' })
  expect(await resolveBook(page, url, late.token)).toBe(200)
  const fresh = await list(page, url)
  const all = await revoke({ all: true, revision: fresh.revision })
  expect(all.status()).toBe(200)
  expect(await all.json()).toEqual({ revoked: fresh.total })
  expect((await list(page, url)).total).toBe(0)
  expect(await resolveBook(page, url, replacement.token)).toBe(401)
  expect(await pingMcp(page, url, late.token)).toBe(401)
  expect((await page.request.get(url + auth + '/me')).status()).toBe(200)
})
