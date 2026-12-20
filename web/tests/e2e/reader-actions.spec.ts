import { expect, test, type Locator, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type { LibraryCommand, LibraryResult } from '../../src/reader/libraryApi.ts'
import type { Entry, Workshop } from '../../src/reader/types.ts'

// Mounted Reader component with controllable read, timeout, and conflict responses.
let server: ViteDevServer
test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false, appType: 'custom',
    server: { host: '127.0.0.1', port: 0 }, logLevel: 'error',
  })
  await server.listen()
})
test.afterAll(async () => { await server?.close() })

const workshop = { key: 'work', id: 'work', title: 'Workshop A' }
const book: Entry = { key: 'book', title: 'Book A', kind: 'book', id: 'b', parent: null, workshop: 'work', scope: null }
const child: Entry = { ...book, key: 'page', title: 'Page B', kind: 'page', parent: 'book' }
const tag: Entry = { ...book, key: 'local', title: 'Local', kind: 'tag', parent: 'book', scope: 'book' }
const entries = [book, child, tag]
const result: LibraryResult = { entry: null, workshop: null, revision: 'preview', count: 1, deleted: [] }

async function mount(page: Page, command?: (c: LibraryCommand) => Promise<LibraryResult | number>,
  catalog: { workshops: Workshop[]; entries: Entry[] } = { workshops: [workshop], entries }) {
  await page.route('**/fixture.html', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><div id="root"></div><script type="module" src="/tests/e2e/fixtures/reader-actions.tsx"></script>' }))
  await page.route('**/src/wasm.ts*', route => route.fulfill({ contentType: 'text/javascript', body: [
    'export async function decode(kind, bytes) { return JSON.parse(new TextDecoder().decode(bytes)) }',
    'export async function encodeWrite(kind, value) { return new TextEncoder().encode(JSON.stringify(value)) }',
  ].join('\n') }))
  await page.route('**/api/v1/**', async route => {
    const url = new URL(route.request().url())
    const path = url.pathname.slice('/api/v1'.length)
    let data: unknown
    if (path === '/search/capabilities') {
      const scoped = url.searchParams.has('book') || url.searchParams.has('workshop')
      return route.fulfill({ json: {
        methods: scoped ? ['exact', 'prefix', 'partial', 'regex', 'vector'] : ['exact', 'prefix', 'partial'],
        preprocess: scoped ? ['whitespace', 'lines'] : ['whitespace'], dictionary: null,
        vector_model: scoped ? 'character-ngram' : undefined,
      } })
    } else if (path === '/library/command') {
      const c: LibraryCommand = JSON.parse(route.request().postData()!)
      data = await command?.(c) ?? result
      if (typeof data === 'number') return route.fulfill({ status: data })
    } else if (path === '/workshops') data = catalog.workshops
    else if (path.endsWith('/tree')) {
      const key = path.split('/')[2]
      data = { workshop: catalog.workshops.find(w => w.key === key), entries: catalog.entries.filter(e => e.workshop === key) }
    } else if (path === '/document-header') {
      const entry = catalog.entries.find(item => item.key === url.searchParams.get('key'))!
      data = { entry, breadcrumbs: [{ segment: 'owner', entry: null }, { segment: entry.key, entry: null }],
        tags: [], can_create_child_page: entry.kind !== 'tag', can_update_document: true, summary: null }
    } else if (path.endsWith('/edit')) data = { entry: catalog.entries.find(e => e.key === path.split('/')[2]), revision: 'edit', body: null }
    else if (path.endsWith('/collection')) data = { items: [], order_revision: '0' }
    else if (path.startsWith('/documents/')) {
      data = { schema_version: 9, 'doc-root': { type: 'section', anchor: 'head', heading: { level: 1, title: 'Text' },
        children: Array.from({ length: 90 }, () => ({ type: 'paragraph', children: [{ type: 'text', text: 'Line' }] })) } }
    } else data = []
    await route.fulfill({ contentType: 'application/msgpack', body: JSON.stringify(data) })
  })
  await page.goto(server.resolvedUrls!.local[0] + 'fixture.html')
  if (catalog.workshops.length) await expect(page.getByRole('article', { name: 'Book A' })).toBeVisible()
  else await expect(page.getByText('WorkShopはありません。')).toBeVisible()
}
const item = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true })
const row = (page: Page, key: string) => page.locator('li[data-entry-key="' + key + '"] > .reader-entry')
const foreground = (page: Page) => page.locator('[data-foreground=true]')
const readerTabs = (page: Page) => foreground(page).getByRole('tablist', { name: '閲覧タブ', exact: true }).getByRole('tab')
const editorTitle = (page: Page) => foreground(page).locator('.editor-document-title:visible')

async function openTitleField(page: Page) {
  await foreground(page).getByRole('tab', { name: '文書', exact: true }).click()
  return foreground(page).getByRole('textbox', { name: '文書タイトル', exact: true })
}

// This isolated fixture mounts Reader without the development entry point.
async function preview(locator: Locator) {
  return locator.evaluate(async (node, path) => {
    const stack: typeof import('../../src/reader/menuStack.ts') = await import(path)
    const rect = node.getBoundingClientRect()
    const x = rect.left + rect.width / 2
    const y = rect.top + rect.height / 2
    const element = document.elementFromPoint(x, y)
    if (!element || !node.contains(element)) throw new Error('Preview target is not visible')
    return stack.menuSnapshot(stack.resolveMenu({ element, x, y, keyboard: false }))?.items
      .flatMap(item => item.kind === 'separator' ? [] : [item.label]) ?? null
  }, '/src/reader/menuStack.ts')
}

test('nested row previews and keyboard menus share layers and refresh only the inspected row', async ({ page }) => {
  const calls: LibraryCommand[] = []
  await mount(page, async command => { calls.push(command); return result })
  let release!: () => void
  const pending = new Promise<void>(resolve => { release = resolve })
  let headers = 0
  await page.route('**/document-header?key=page', async route => {
    headers++
    await pending
    await route.fallback()
  })
  const title = row(page, 'page').locator('strong')
  await row(page, 'book').focus()
  await title.evaluate(async (node, path) => {
    const stack: typeof import('../../src/reader/menuStack.ts') = await import(path)
    stack.registerMenuLayer(node.closest('button')!, () => [{ op: 'remove', ids: ['reader.cut'] }])
  }, '/src/reader/menuStack.ts')
  const before = await preview(title)
  expect(before).toContain('Pageのコピー')
  expect(before).not.toContain('Pageの切取り')
  expect(before).not.toContain('文書を編集')
  expect(await preview(page.locator('.reader-nav-body'))).toEqual(['新規文書の作成', '削除済み文書', 'アップロード'])
  await expect(row(page, 'book')).toBeFocused()
  await expect(row(page, 'page')).toHaveAttribute('aria-pressed', 'false')
  await expect(page.getByRole('menu')).toHaveCount(0)
  expect(headers).toBe(0)
  await row(page, 'page').press('Shift+F10')
  await expect(page.getByRole('menuitem')).toHaveText(before!)
  release()
  await expect(item(page, '文書を編集')).toBeVisible()
  await expect(page.getByRole('menuitem')).toHaveText((await preview(title))!)
  expect(await preview(row(page, 'book').locator('strong'))).not.toContain('文書を編集')
  await expect(item(page, '文書を開く')).toBeFocused()
  await item(page, 'Pageのコピー').click()
  expect(await preview(row(page, 'book'))).not.toContain('Pageの貼付け')
  expect(calls).toHaveLength(0)
  await row(page, 'book').press('ContextMenu')
  await expect(item(page, 'Pageの貼付け')).toBeVisible()
  await expect(item(page, '文書を編集')).toBeVisible()
  await expect(page.getByRole('menuitem')).toHaveText((await preview(row(page, 'book')))!)
  expect(calls).toHaveLength(1)
})

test('an open viewer menu follows the pane header even if the separate menu request fails', async ({ page }) => {
  await mount(page)
  let release!: () => void
  const pending = new Promise<void>(resolve => { release = resolve })
  let requests = 0
  await page.route('**/document-header?key=page', async route => {
    if (++requests > 1) return route.fulfill({ status: 503 })
    await pending
    await route.fallback()
  })
  await row(page, 'page').dblclick()
  await expect.poll(() => requests).toBe(1)
  await page.locator('.reader-main').press('ContextMenu')
  await expect(item(page, '新しいタブに複製')).toBeVisible()
  await expect(item(page, '編集')).toHaveCount(0)
  release()
  await expect(item(page, '編集')).toBeVisible()
  await expect(item(page, '新しいタブに複製')).toBeFocused()
})

test('document previews preserve text selection and skip native controls and collections', async ({ page }) => {
  await mount(page)
  const title = page.locator('.reader-document-title strong')
  await expect(page.locator('[data-collection-switch=header]')).toBeVisible()
  await expect(page.locator('.reader-document-actions button').last()).toBeEnabled()
  await title.evaluate(node => window.getSelection()!.selectAllChildren(node))
  const labels = await preview(title)
  expect(labels).toEqual(['新しいタブに複製', '編集', '新しいタブで編集', 'リンクのコピー', 'ダウンロード', 'アップロード'])
  expect(await page.evaluate(() => window.getSelection()!.toString())).toBe('Book A')
  expect(await preview(page.getByRole('combobox', { name: 'WorkShop', exact: true }))).toBeNull()
  const button = page.locator('[data-collection-switch=header]')
  expect(await preview(button)).toBeNull()
  await title.click({ button: 'right' })
  await expect(page.getByRole('menuitem')).toHaveText(labels!)
  await page.keyboard.press('Escape')
  await button.click()
  expect(await preview(page.locator('.reader-collection-header h1'))).toBeNull()
  await page.locator('.reader-main').press('ContextMenu')
  await expect(page.getByRole('menu')).toHaveCount(0)
})

test('nested navigation and an inactive reading pane retain selection until an action and copy the source scroll', async ({ page }) => {
  await page.setViewportSize({ width: 1500, height: 900 })
  await mount(page)
  await row(page, 'page').click({ button: 'right' })
  await expect(row(page, 'book')).toHaveAttribute('aria-current', 'page')
  await item(page, '新しいタブで文書を開く').click()
  await item(page, '文書を新しい垂直分割ペインで開く').click()
  await expect(foreground(page).getByRole('article', { name: 'Page B' })).toBeVisible()
  const source = page.locator('[data-foreground=false]')
  const body = source.locator('.reader-main')
  await body.evaluate(el => { el.scrollTop = 260 })
  await body.click({ button: 'right', position: { x: 25, y: 50 } })
  await expect(foreground(page).getByRole('article', { name: 'Page B' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(foreground(page).getByRole('article', { name: 'Page B' })).toBeVisible()
  await source.getByRole('group', { name: '文書情報' }).click({ button: 'right' })
  await item(page, '新しいタブに複製').click()
  await item(page, '現在のペインに複製').click()
  const copy = foreground(page).locator('.reader-main')
  await expect(copy).toHaveAttribute('data-position-ready', 'true')
  expect(await copy.evaluate(el => el.scrollTop)).toBe(260)
  await expect(readerTabs(page)).toHaveCount(2)
})

test('tag scope follows the clicked row and text inputs retain native context menus', async ({ page }) => {
  const calls: LibraryCommand[] = []
  await mount(page, async cmd => { calls.push(cmd); return result })
  await page.getByRole('button', { name: 'Tags', exact: true }).click()
  await row(page, 'local').press('Shift+F10')
  await item(page, '新規文書の作成').click()
  await item(page, '新規Tagの作成').click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Workshop A / Book A')
  await dialog.getByRole('textbox', { name: 'タイトル' }).fill('My Tag')
  await dialog.getByRole('button', { name: '作成', exact: true }).click()
  await expect(dialog).toHaveCount(0)
  expect(calls).toEqual([{ action: 'create_tag', title: 'My Tag', id: null, workshop_key: 'work', book_key: 'book',
    request_id: expect.any(String) }])
  await page.getByRole('searchbox').click({ button: 'right' })
  await expect(page.getByRole('menu')).toHaveCount(0)
  await page.getByRole('combobox', { name: 'WorkShop', exact: true }).press('Shift+F10')
  await expect(page.getByRole('menu')).toHaveCount(0)
})

test('ignored paste previews cannot retarget a newer menu, and uncertain writes replay exactly once with their revision', async ({ page }) => {
  const calls: LibraryCommand[] = []
  let release!: () => void
  const slow = new Promise<void>(resolve => { release = resolve })
  await mount(page, async cmd => {
    calls.push(cmd)
    if (cmd.action === 'check_paste' && cmd.target.target_key === 'local') {
      await slow
      return { ...result, revision: 'old' }
    }
    if (cmd.action === 'check_paste' && cmd.target.target_key === 'page') return 400
    if (cmd.action === 'paste' && calls.filter(c => c.action === 'paste').length === 1) return 503
    return result
  })
  await row(page, 'page').press('ContextMenu')
  await item(page, 'Pageのコピー').click()
  await row(page, 'local').click({ button: 'right' })
  await expect.poll(() => calls.length).toBe(1)
  await row(page, 'page').click({ button: 'right' })
  release()
  await expect.poll(() => calls.length).toBe(2)
  await expect(item(page, 'Pageの貼付け')).toHaveCount(0)
  await row(page, 'book').click({ button: 'right' })
  await item(page, 'Pageの貼付け').click()
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('alert')).toContainText('同じ要求')
  await dialog.getByRole('button', { name: '再試行' }).click()
  await expect(dialog).toHaveCount(0)
  const writes = calls.filter(c => c.action === 'paste')
  expect(writes).toHaveLength(2)
  expect(writes[1]).toEqual(writes[0])
  expect(writes[0]).toEqual({ action: 'paste', request_id: expect.any(String), revision: 'preview',
    target: { source_key: 'page', workshop_key: 'work', target_key: 'book', mode: 'copy' } })
})

test('delete and restore use the inspected count and revision and require a fresh preview after a conflict', async ({ page }) => {
  const calls: LibraryCommand[] = []
  await mount(page, async cmd => {
    calls.push(cmd)
    if (cmd.action === 'delete' && calls.filter(c => c.action === 'delete').length === 1) return 409
    if (cmd.action === 'check_delete') return { ...result, count: 13, revision: 'v' + calls.length }
    if (cmd.action === 'list_deleted') return { ...result, revision: 'trash', deleted: [{ entry: book, count: 13 }] }
    return result
  })
  await row(page, 'book').press('Shift+F10')
  await item(page, 'Bookの削除').click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('13件')
  await dialog.getByRole('button', { name: '削除', exact: true }).click()
  await expect(dialog).toContainText('競合')
  await expect(dialog.getByRole('button', { name: '削除', exact: true })).toHaveCount(0)
  await dialog.getByRole('button', { name: '再読み込み' }).click()
  await dialog.getByRole('button', { name: '削除', exact: true }).click()
  await expect(dialog).toHaveCount(0)
  await page.locator('.reader-nav-body').press('ContextMenu')
  await item(page, '削除済み文書').click()
  await dialog.getByRole('button', { name: 'Book Aを復元' }).click()
  await expect.poll(() => calls.map(c => c.action)).toEqual(['check_delete', 'delete', 'check_delete', 'delete',
    'list_deleted', 'restore', 'list_deleted'])
  const operations = calls.filter((command): command is Extract<LibraryCommand, { action: 'delete' | 'restore' }> =>
    command.action === 'delete' || command.action === 'restore')
  expect(operations.map(command => [command.key, command.revision])).toEqual([['book', 'v1'], ['book', 'v3'], ['book', 'trash']])
})

test('opening a document in the tree restores its live draft and editor inputs keep their native menus', async ({ page }) => {
  await mount(page)
  await row(page, 'page').press('ContextMenu')
  await item(page, '文書を編集').click()
  const title = await openTitleField(page)
  await title.fill('Local draft')
  await title.press('Shift+F10')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await row(page, 'page').click({ button: 'right' })
  await item(page, '文書を開く').click()
  await expect(page.getByRole('article', { name: 'Page B' })).toBeVisible()
  await expect(readerTabs(page)).toHaveCount(2)
  await row(page, 'page').dblclick()
  await expect(editorTitle(page)).toHaveText('Local draft')
  await row(page, 'page').press('ContextMenu')
  await item(page, '新しいタブで文書を編集').click()
  await item(page, '文書を新しい水平分割ペインで編集').click()
  await expect(page.locator('[data-reader-pane]')).toHaveCount(1)
  await expect(readerTabs(page)).toHaveCount(2)
  await expect(editorTitle(page)).toHaveText('Local draft')
})

test('copying a tree link falls back to a selected URL for the clicked entry', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(navigator, 'clipboard', {
    value: { writeText: async () => { throw new Error('unavailable') } },
  }))
  await mount(page)
  await row(page, 'page').press('ContextMenu')
  await item(page, 'リンクのコピー').click()
  const url = page.getByRole('dialog').getByRole('textbox')
  const value = new URL(await url.inputValue())
  expect(value.searchParams.get('read')).toBe('owner/page')
  await expect(url).toBeFocused()
  expect(await url.evaluate((input: HTMLInputElement) => input.selectionEnd! - input.selectionStart!)).toBe(value.href.length)
  await expect(row(page, 'book')).toHaveAttribute('aria-current', 'page')
})

test('moving a book to another workshop retains a descendant editor and its unsaved draft through reload', async ({ page }) => {
  const second = { key: 'second', id: 'second', title: 'Workshop B' }
  const catalog = { workshops: [workshop, second], entries: [...entries] }
  await mount(page, async cmd => {
    if (cmd.action === 'paste') catalog.entries = entries.map(e => ({ ...e, workshop: second.key }))
    return result
  }, catalog)
  await row(page, 'page').press('ContextMenu')
  await item(page, '文書を編集').click()
  const title = await openTitleField(page)
  await title.fill('Cross-workshop draft')
  await expect(page.getByText('端末に下書き保存済み')).toBeVisible()
  await row(page, 'book').press('ContextMenu')
  await item(page, 'Bookの切取り').click()
  const selector = page.getByRole('combobox', { name: 'WorkShop', exact: true })
  await selector.selectOption(second.key)
  await expect(row(page, 'book')).toHaveCount(0)
  await page.locator('.reader-nav-body').press('ContextMenu')
  await item(page, 'Bookの貼付け').click()
  await expect(row(page, 'page')).toBeVisible()
  await row(page, 'page').dblclick()
  await expect(editorTitle(page)).toHaveText('Cross-workshop draft')
  await expect(selector).toHaveValue(second.key)
  await page.reload()
  await expect(editorTitle(page)).toHaveText('Cross-workshop draft')
  await expect(selector).toHaveValue(second.key)
})

test('creation selects each new workshop and opens the created book and local tag', async ({ page }) => {
  const catalog: { workshops: Workshop[]; entries: Entry[] } = { workshops: [], entries: [] }
  await mount(page, async cmd => {
    if (cmd.action === 'create_workshop') {
      const created = { key: cmd.id, id: cmd.id, title: cmd.title }
      catalog.workshops.push(created)
      return { ...result, workshop: created }
    }
    if (cmd.action === 'create_tag') {
      catalog.entries.push(tag)
      return { ...result, entry: tag }
    }
    if (cmd.action === 'create_book') {
      catalog.entries.push(book)
      return { ...result, entry: book }
    }
    return result
  }, catalog)
  const background = page.locator('.reader-nav-body')
  await background.press('ContextMenu')
  await item(page, '新規文書の作成').click()
  await expect(item(page, '新規Bookの作成')).toHaveCount(0)
  await item(page, '新規WorkShopの作成').click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('タイトル').fill(workshop.title)
  await expect(dialog.getByRole('button', { name: '作成' })).toBeDisabled()
  await dialog.getByLabel('ID').fill(workshop.id)
  await dialog.getByRole('button', { name: '作成' }).click()
  await expect(page.getByRole('combobox', { name: 'WorkShop', exact: true })).toHaveValue(workshop.key)
  await background.press('ContextMenu')
  await item(page, '新規文書の作成').click()
  await item(page, '新規Bookの作成').click()
  await dialog.getByLabel('タイトル').fill(book.title)
  await dialog.getByRole('button', { name: '作成' }).click()
  await expect(page.getByRole('article', { name: book.title })).toBeVisible()
  await row(page, 'book').press('ContextMenu')
  await item(page, '新規文書の作成').click()
  await item(page, '新規Tagの作成').click()
  await dialog.getByLabel('タイトル').fill(tag.title)
  await dialog.getByRole('button', { name: '作成' }).click()
  await expect(page.getByRole('group', { name: '文書情報', exact: true })).toContainText('Book Local Tag')
  await background.press('ContextMenu')
  await item(page, '新規文書の作成').click()
  await item(page, '新規WorkShopの作成').click()
  await dialog.getByLabel('タイトル').fill('Second workshop')
  await dialog.getByLabel('ID').fill('second')
  await dialog.getByRole('button', { name: '作成' }).click()
  await expect(page.getByRole('combobox', { name: 'WorkShop', exact: true })).toHaveValue('second')
})

test('an ID collision explains why a cut cannot be pasted while other incompatible targets stay silent', async ({ page }) => {
  await mount(page, async cmd => cmd.action === 'check_paste' && cmd.target.target_key === 'book' ? 409 : 400)
  await row(page, 'page').press('ContextMenu')
  await item(page, 'Pageの切取り').click()
  await row(page, 'book').press('ContextMenu')
  await expect(page.getByRole('status').filter({ hasText: '移動先に同じID' })).toBeVisible()
  await expect(item(page, 'Pageの貼付け')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await row(page, 'local').press('ContextMenu')
  await expect(page.getByRole('status').filter({ hasText: '移動先に同じID' })).toHaveCount(0)
  await expect(item(page, 'Pageの貼付け')).toHaveCount(0)
})

test('advanced search submits the visible pane context and restores the precise search across tab changes and reload', async ({ page }) => {
  await page.setViewportSize({ width: 1500, height: 900 })
  await mount(page)
  await row(page, 'page').press('ContextMenu')
  await item(page, '新しいタブで文書を開く').click()
  await item(page, '文書を新しい垂直分割ペインで開く').click()
  const requests: import('../../src/reader/searchTypes.ts').SearchInput[] = []
  await page.route('**/api/v1/search', async route => {
    expect(route.request().method()).toBe('QUERY')
    expect(route.request().headers()['x-sousarc-csrf']).toBe('1')
    expect(route.request().headers()['content-type']).toBe('application/json')
    requests.push(route.request().postDataJSON())
    await route.fulfill({ json: { hits: [{
      entry: child, field: 'body', anchor: 'head', snippet: '交換札の本文', score: 1.25,
      proximity: { active_distance: 0, anchor_distance: 0, active_strength: 1, anchor_strength: 1, bonus: 0.2 },
      evidence: [{ method: 'regex', term: '交換札', field: 'body', fragment: 0, anchor: 'head', start: 0, end: 9,
        raw: 1, normalized: 1, contribution: 2 }],
    }], incomplete: true } })
  })
  const trigger = page.getByRole('button', { name: /^詳細検索/ })
  await trigger.click()
  const settings = page.getByRole('dialog', { name: '詳細検索' })
  await expect(settings).not.toHaveAttribute('aria-modal', 'true')
  await settings.getByLabel('検索語', { exact: true }).fill('交換札 AND NOT 廃止')
  await settings.getByRole('checkbox', { name: /条件式/ }).check()
  await settings.getByLabel('正規表現', { exact: true }).check()
  await settings.getByLabel('正規表現の重み').fill('2')
  await settings.getByLabel('一致の根拠を表示').check()
  await settings.getByLabel('前処理').selectOption('lines')
  await settings.getByLabel('並び順').selectOption('tree')
  await settings.getByLabel('アンカーページ').selectOption(child.key)
  await settings.getByText('関係の重み', { exact: true }).click()
  await settings.getByRole('spinbutton', { name: '内部リンク' }).fill('7')
  await settings.getByRole('button', { name: '検索する' }).click()
  const results = foreground(page).getByRole('region', { name: '検索結果' })
  await expect(results.getByRole('status')).toContainText('一部の結果')
  await results.getByText('一致の根拠（1）').click()
  await expect(results).toContainText('0–9 バイト')
  await expect(results).toContainText('距離による加点 0.2')
  expect(requests).toHaveLength(1)
  const submitted = requests[0]
  expect(submitted).toMatchObject({ workshop: 'work', preprocess: 'lines', sort: 'tree', explain: true,
    methods: { regex: 2 }, context: { anchor_page: child.key, weights: { link: 7 } },
    condition: { and: [{ term: '交換札' }, { not: { term: '廃止' } }] } })
  expect(submitted.context!.active_documents?.sort()).toEqual([book.key, child.key].sort())
  expect(submitted.query).toBeUndefined()
  await expect(page.locator('[data-foreground=false]').getByRole('article', { name: book.title })).toBeVisible()
  await page.reload()
  await expect(results.getByRole('button', { name: /^Page B/ })).toBeVisible()
  expect(requests.at(-1)).toEqual(submitted)
  await trigger.click()
  await expect(settings.getByLabel('アンカーページ')).toHaveValue(child.key)
  await settings.getByText('関係の重み', { exact: true }).click()
  await expect(settings.getByLabel('内部リンク')).toHaveValue('7')
  await settings.getByLabel('アンカーページ').selectOption('')
  await settings.getByRole('radio', { name: '全WorkShop' }).check()
  await expect(settings.getByLabel('正規表現', { exact: true })).toBeDisabled()
  await expect(settings.getByLabel('前処理')).toHaveValue('whitespace')
  await settings.getByLabel('検索語', { exact: true }).press('Escape')
  await expect(trigger).toBeFocused()
  await foreground(page).getByRole('button', { name: '新しいタブを開く', exact: true }).click()
  await expect(page.getByRole('searchbox')).toHaveValue('')
  await foreground(page).getByRole('tab', { name: /検索「/ }).click()
  await expect(page.getByRole('searchbox')).toHaveValue('交換札 AND NOT 廃止')
  await trigger.click()
  await expect(settings.getByRole('radio', { name: '全WorkShop' })).toBeChecked()
  await expect(settings.getByLabel('アンカーページ')).toHaveValue('')
})

test('a restored legacy search reads MessagePack by GET until the next submission', async ({ page }) => {
  await mount(page)
  const urls: string[] = []
  await page.route('**/api/v1/search?*', route => {
    expect(route.request().method()).toBe('GET')
    expect(route.request().headers().accept).toBe('application/msgpack')
    urls.push(route.request().url())
    return route.fulfill({ contentType: 'application/msgpack', body: JSON.stringify([{
      entry: child, anchor: 'head', field: 'body', snippet: 'legacy hit',
    }]) })
  })
  await page.addInitScript(() => {
    const key = 'sousarc.reader.tabs.v2'
    const state = JSON.parse(sessionStorage.getItem(key)!)
    state.tabs[0].search = { query: 'restored', workshop: 'work' }
    state.tabs[0].showingSearch = true
    sessionStorage.setItem(key, JSON.stringify(state))
  })
  await page.reload()
  const results = page.getByRole('region', { name: '検索結果' })
  await expect(results).toContainText('legacy hit')
  expect(await preview(results.locator('h1'))).toBeNull()
  expect(new URL(urls.at(-1)!).searchParams.get('q')).toBe('restored')
  await page.route('**/api/v1/search', route => {
    expect(route.request().method()).toBe('QUERY')
    return route.fulfill({ json: { hits: [], incomplete: false } })
  })
  await page.getByRole('search').getByRole('button', { name: 'Search', exact: true }).click()
  await expect(page.getByRole('region', { name: '検索結果' })).toContainText('一致する文書はありません')
})

test('on a narrow screen the Book scope stays inside the floating window and a failed search can retry', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 680 })
  await mount(page)
  let calls = 0
  await page.route('**/api/v1/search/books/*/revision', route => route.fulfill({ status: 503 }))
  await page.route('**/api/v1/search', route => {
    const request = route.request().postDataJSON()
    expect(request.book).toBe(book.key)
    expect(request.workshop).toBe(workshop.key)
    expect(request.context.active_documents).toEqual([book.key])
    return ++calls === 1 ? route.fulfill({ status: 503 }) : route.fulfill({ json: { hits: [], incomplete: false } })
  })
  await page.getByRole('button', { name: /^詳細検索/ }).click()
  const dialog = page.getByRole('dialog', { name: '詳細検索' })
  await dialog.getByRole('radio', { name: /現在のBook/ }).check()
  await dialog.getByRole('searchbox').fill('森')
  await expect(dialog.getByLabel('正規表現', { exact: true })).toBeEnabled()
  await expect(dialog.getByLabel('アンカーページ').locator('option')).toHaveCount(2)
  const body = dialog.locator('.window-widget__body')
  expect(await body.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true)
  const rect = await dialog.boundingBox()
  expect(rect!.x).toBeGreaterThanOrEqual(0)
  expect(rect!.x + rect!.width).toBeLessThanOrEqual(390)
  await dialog.getByRole('button', { name: '検索する' }).click()
  const results = page.getByRole('region', { name: '検索結果' })
  await expect(results.getByRole('alert')).toBeVisible()
  await results.getByRole('button', { name: '再試行' }).click()
  await expect(results.getByRole('status')).toHaveText('一致する文書はありません。')
  expect(calls).toBe(2)
})
