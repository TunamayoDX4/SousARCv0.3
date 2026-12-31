import { test as base, expect, type Locator, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import type { DocumentHeader, EditSnapshot, SaveReceipt, Tree } from '../../src/reader/types.ts'
import type { VerifierProtocol } from '../../src/auth/api.ts'
import { account, button, userMenuButton, enablePasskey, saveRecoveryCodes } from './auth-helpers.ts'
import { startHarness } from './harness.ts'

export const owner = 'sprite-owner'
export const book = { key: '01a1cdde-1b0b-7a36-8d65-29143df2e2f1', title: 'スプライト設定', id: 'sprites-ideas' }
export const life = { key: '01a1cdde-1b0b-7b0c-a925-b85f03a58d77', title: 'スプライトの生態', id: 'sprites-life' }
export const money = { key: '01a1cdde-1b0b-7fde-8102-7cfcf0df912f', title: 'スプライトの通貨', anchor: '_FbFaMe64-c' }
export const editPath = (key: string) => '/api/v1/documents/' + key + '/edit'
export const createPath = '/api/v1/pages'
export const header = (container: Page | Locator) => container.getByRole('group', { name: '文書情報', exact: true })
export const form = (container: Page | Locator) => container.getByRole('form', { name: '文書の編集', exact: true })
export const readerTabList = (container: Page | Locator) => container.locator('[role="tablist"][aria-label="閲覧タブ"]')
export const editorTitle = (container: Page | Locator) => form(container).locator('.editor-document-title')
export const titleField = (container: Page | Locator) => form(container).getByRole('textbox', { name: '文書タイトル', exact: true })
export const documentTab = (container: Page | Locator) => form(container).getByRole('tab', { name: '文書', exact: true })
export const pageDialog = (page: Page) => page.getByRole('dialog', { name: '新規Pageの作成', exact: true })
export const pageTitle = (dialog: Locator) => dialog.getByRole('textbox', { name: 'タイトル', exact: true })
export const pageId = (dialog: Locator) => dialog.getByRole('textbox', { name: 'ID（任意）', exact: true })
export const pageSummary = (dialog: Locator) => dialog.getByRole('textbox', { name: /^一言要約(?:（任意）)?$/ })
export const pageOverview = (dialog: Locator) => dialog.getByRole('textbox', { name: /^概要(?:（任意、Markdown）)?$/ })
export const tree = (page: Page) => page.getByRole('list', { name: 'SousARCの文書ツリー' })
export const entry = (list: Locator, title: string) => list.getByRole('button').filter({ has: list.page().getByText(title, { exact: true }) })
export const article = (container: Page | Locator, name: string) => container.getByRole('article', { name, exact: true })

export async function register(page: Page, url: string, id: string) {
  await page.goto(url)
  await enablePasskey(page)
  const auth = account(page)
  await button(auth, '新規登録').click()
  await auth.getByLabel('利用者 ID').fill(id)
  await auth.getByLabel('表示名').fill(id)
  await button(auth, '認証器の登録へ').click()
  await auth.getByRole('radio', { name: 'パスキー', exact: true }).check()
  await button(auth, '認証器を登録').click()
  await saveRecoveryCodes(page)
  await expect(userMenuButton(page)).toHaveAccessibleName(id)
}

type Harness = Awaited<ReturnType<typeof startHarness>>
export const test = base.extend<{
  library: Harness
  publicPath: string | undefined
  batchExport: boolean | undefined
  maxRelationHops: number | undefined
  verifierProtocols: VerifierProtocol[] | undefined
}>({
  publicPath: [undefined, { option: true }],
  batchExport: [undefined, { option: true }],
  maxRelationHops: [undefined, { option: true }],
  verifierProtocols: [undefined, { option: true }],
  library: async ({ page, publicPath, batchExport, maxRelationHops, verifierProtocols }, use, info) => {
    const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
      emailDelivery: false, publicPath, batchExport, maxRelationHops, verifierProtocols,
    })
    try {
      await register(page, harness.base + '/', owner)
      await harness.seed(owner)
      await page.reload()
      await expect(article(page, book.title).getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
      await use(harness)
    } finally {
      await harness.close()
    }
  },
})

// Decode the actual server bytes with the generated bindings from the same web build as the reader.
async function loadWire() {
  const moduleUrl = new URL('../../src/generated/sousarc_ssdf.js', import.meta.url)
  const bindings = await import(moduleUrl.href) as {
    initSync(options: { module: Uint8Array }): unknown
    decode(kind: string, bytes: Uint8Array): unknown
    encode_write(kind: string, value: unknown): Uint8Array
    range_basis(document: string, body: unknown, target: unknown): string
  }
  bindings.initSync({ module: await readFile(new URL('sousarc_ssdf_bg.wasm', moduleUrl)) })
  return bindings
}
let bindings: ReturnType<typeof loadWire> | undefined
export const wire = () => bindings ??= loadWire()
type ReadModels = { editSnapshot: EditSnapshot; documentHeader: DocumentHeader; tree: Tree }

// The test routes start at /api/v1. Resolve them against the actual reader entry (P/).
function readerApiUrl(page: Page, path: string) {
  return new URL(path.startsWith('/api/v1/') ? '.' + path : path, page.url()).href
}

export async function read<K extends keyof ReadModels>(page: Page, path: string, kind: K): Promise<ReadModels[K]> {
  const response = await page.request.get(readerApiUrl(page, path))
  expect(response.status()).toBe(200)
  expect(response.headers()['content-type']).toContain('application/msgpack')
  return (await wire()).decode(kind, await response.body()) as ReadModels[K]
}
export const snapshot = (page: Page, key: string) => read(page, editPath(key), 'editSnapshot')

export async function edit(container: Page | Locator, tab: '基本' | '文書' = '文書') {
  await button(header(container), '編集').click()
  if (tab === '文書') {
    await documentTab(container).click()
    await expect(titleField(container)).toBeEditable()
  } else {
    await expect(form(container).getByRole('tab', { name: tab, exact: true })).toHaveAttribute('aria-selected', 'true')
  }
}

export async function openChildPageDialog(page: Page, source: Page | Locator = page) {
  await button(header(source), '子ページ作成').click()
  const dialog = pageDialog(page)
  await expect(dialog).toBeVisible()
  await expect(pageTitle(dialog)).toBeEditable()
  return dialog
}

export async function confirmPage(page: Page, title: string, pane: Page | Locator = page): Promise<SaveReceipt> {
  const dialog = pageDialog(page)
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === createPath && r.request().method() === 'POST'),
    button(dialog, '作成').click(),
  ])
  expect(response.ok(), '作成 HTTP ' + response.status()).toBe(true)
  expect(response.headers()['content-type']).toContain('application/msgpack')
  const receipt = (await wire()).decode('saveReceipt', await response.body()) as SaveReceipt
  await expect(dialog).toBeHidden()
  await expect(editorTitle(pane)).toHaveText(title)
  await expect(form(pane).getByRole('tab', { name: '基本', exact: true })).toHaveAttribute('aria-selected', 'true')
  return receipt
}

export async function postDocument(page: Page, path: string, kind: 'create' | 'update', value: object) {
  const body = Array.from((await wire()).encode_write(kind, value))
  return page.evaluate(async ({ path, body }) => (await fetch(path, {
    method: 'POST', credentials: 'same-origin',
    headers: { 'Content-Type': 'application/msgpack', 'X-SousARC-CSRF': '1' },
    body: new Uint8Array(body),
  })).status, { path: readerApiUrl(page, path), body })
}

export async function seedTags(page: Page, library: Harness, mode?: 'tree-order') {
  const me = await page.request.get(library.url + '/api/v1/auth/me')
  expect(me.ok()).toBe(true)
  const { entry: root } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  await library.seedEditorTags((await me.json()).key, root.workshop!, root.key, mode)
  await library.reindex(owner)
  await page.reload()
  if (!mode) await expect(header(page).getByRole('list', { name: '付与タグ' }).getByRole('button')).toHaveCount(3)
  return read(page, '/api/v1/workshops/' + root.workshop + '/tree', 'tree')
}

export function watchMoveFeedback(page: Page) {
  const diagnostics: string[] = []
  let dialogs = 0
  page.on('console', message => {
    // Chromium's own "Failed to load resource" has no console API arguments.
    if (!message.args().length) return
    const code = message.text()
    if (message.type() === 'info' && code.includes('React DevTools')) return
    if (message.args().length === 1 && ['tree.move.denied', 'tree.move.unknown', 'tree.refresh.failure'].includes(code)) {
      diagnostics.push(code)
    } else {
      diagnostics.push('unexpected')
    }
  })
  page.on('dialog', async dialog => {
    dialogs++
    await dialog.dismiss()
  })
  return { diagnostics, dialogs: () => dialogs }
}
