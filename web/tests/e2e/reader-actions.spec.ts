import { expect, test, type Page } from '@playwright/test'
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
    if (path === '/library/command') {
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
    else if (path.startsWith('/documents/')) {
      data = { schema_version: 2, 'doc-root': { type: 'section', anchor: 'head', heading: { level: 1, title: 'Text' },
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
  await expect(foreground(page).getByRole('tab')).toHaveCount(2)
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
  expect(calls.filter(c => c.action === 'delete' || c.action === 'restore').map(c => [c.key, c.revision]))
    .toEqual([['book', 'v1'], ['book', 'v3'], ['book', 'trash']])
})

test('explicit reading leaves a live draft editable by left-click and editor inputs keep their native menus', async ({ page }) => {
  await mount(page)
  await row(page, 'page').press('ContextMenu')
  await item(page, '文書を編集').click()
  const title = page.getByRole('textbox', { name: '文書タイトル' })
  await title.fill('Local draft')
  await title.press('Shift+F10')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await row(page, 'page').click({ button: 'right' })
  await item(page, '文書を開く').click()
  await expect(page.getByRole('article', { name: 'Page B' })).toBeVisible()
  await expect(page.getByRole('tab')).toHaveCount(2)
  await row(page, 'page').click()
  await expect(title).toHaveValue('Local draft')
  await row(page, 'page').press('ContextMenu')
  await item(page, '新しいタブで文書を編集').click()
  await item(page, '文書を新しい水平分割ペインで編集').click()
  await expect(page.locator('[data-reader-pane]')).toHaveCount(1)
  await expect(page.getByRole('tab')).toHaveCount(2)
  await expect(title).toHaveValue('Local draft')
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
  const title = page.getByRole('textbox', { name: '文書タイトル' })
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
  await row(page, 'page').click()
  await expect(title).toHaveValue('Cross-workshop draft')
  await expect(selector).toHaveValue(second.key)
  await page.reload()
  await expect(title).toHaveValue('Cross-workshop draft')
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
