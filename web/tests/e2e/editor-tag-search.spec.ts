import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type { Entry } from '../../src/reader/types.ts'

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
const book: Entry = { key: 'book', title: 'Book A', kind: 'book', id: 'b', parent: null, workshop: workshop.key, scope: null }
const edited: Entry = { ...book, key: 'page', title: 'Page B', kind: 'page', parent: book.key }
const local: Entry = { ...book, key: 'local', id: 'local-tag', title: 'ローカルタグ', kind: 'tag', parent: book.key, scope: 'book' }
const shared: Entry = { ...local, key: 'shared', id: 'shared-tag', title: '共有タグ', parent: null, scope: 'workshop' }
const global: Entry = { ...shared, key: 'global', id: 'global-tag', title: '公開タグ', workshop: null, scope: 'global' }
const otherBook: Entry = { ...book, key: 'other-book', title: 'Book C' }
const unassignable: Entry = { ...local, key: 'other-tag', title: '別のBookのタグ', parent: otherBook.key }
const entries = [book, edited, local, otherBook, unassignable, shared, global]
const hit = (entry: Entry, score: number) => ({ entry, score, field: 'title', anchor: null, snippet: '' })

async function openPicker(page: Page) {
  await page.route('**/fixture.html', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><div id="root"></div><script type="module" src="/tests/e2e/fixtures/reader-actions.tsx"></script>' }))
  await page.route('**/src/wasm.ts*', route => route.fulfill({ contentType: 'text/javascript', body:
    'export async function decode(kind, bytes) { return JSON.parse(new TextDecoder().decode(bytes)) }' }))
  await page.route('**/api/v1/**', async route => {
    const url = new URL(route.request().url())
    const path = url.pathname.slice('/api/v1'.length)
    let data: unknown = []
    if (path === '/workshops') data = [workshop]
    else if (path.endsWith('/tree')) data = { workshop, entries }
    else if (path === '/document-header') {
      const entry = entries.find(item => item.key === url.searchParams.get('key'))!
      data = { entry, tags: [], breadcrumbs: [], can_update_document: true, summary: null }
    } else if (path.endsWith('/edit')) data = { entry: edited, revision: '1', body: null, tags: [local] }
    else if (path.endsWith('/collection')) data = { items: [], order_revision: '0' }
    else if (path.startsWith('/documents/')) return route.fulfill({ status: 204 })
    await route.fulfill({ contentType: 'application/msgpack', body: JSON.stringify(data) })
  })
  await page.goto(server.resolvedUrls!.local[0] + 'fixture.html')
  await page.locator(`li[data-entry-key="${edited.key}"] > .reader-entry`).dblclick()
  await page.getByRole('button', { name: '編集', exact: true }).click()
  await page.getByRole('tab', { name: '文書', exact: true }).click()
  await page.getByRole('button', { name: 'タグを選択', exact: true }).click()
  return page.getByRole('dialog', { name: 'タグを選択' })
}

test('the editor tag search uses the edited page context and ranks only assignable tags', async ({ page }) => {
  const picker = await openPicker(page)
  const input = picker.getByRole('searchbox', { name: 'タグ名・IDで検索' })
  const labels = picker.locator('.editor-tag-picker__option .editor-tag-chip__label')
  await expect(input).toBeFocused()
  await expect(labels).toHaveText([local.title, shared.title, global.title])
  await expect(picker.getByRole('checkbox', { name: /ローカルタグ/ })).toBeChecked()

  const calls: unknown[] = []
  await page.route('**/api/v1/search', route => {
    const request = route.request()
    expect(request.method()).toBe('QUERY')
    expect(request.headers()['x-sousarc-csrf']).toBe('1')
    calls.push(request.postDataJSON())
    return route.fulfill({ json: { incomplete: true, hits: [
      hit({ ...local, title: '古い名前' }, 1), hit(unassignable, 30), hit(edited, 20),
      hit(global, 2), hit(global, 0), hit({ ...shared, key: 'unknown' }, 10),
    ] } })
  })
  await input.fill('  tag  ')
  await expect(labels).toHaveText([global.title, local.title])
  expect(calls).toEqual([{
    query: 'tag', workshop: workshop.key, kinds: ['tag'], fields: ['title', 'id'], sort: 'relevance',
    limit: 200, context: { anchor_page: edited.key, active_documents: [edited.key] },
  }])
  await expect(picker.getByRole('status')).toContainText('検索の上限に達したため、結果は一部です。')
  await expect(picker.getByRole('checkbox', { name: /ローカルタグ/ })).toBeChecked()
  await picker.getByRole('checkbox', { name: /公開タグ/ }).check()
  await picker.getByRole('button', { name: '検索語をクリア' }).click()
  await expect(input).toHaveValue('')
  await expect(input).toBeFocused()
  await expect(labels).toHaveText([local.title, shared.title, global.title])
  await expect(picker.getByRole('checkbox', { name: /公開タグ/ })).toBeChecked()
  await expect(picker.getByRole('status')).toBeEmpty()
  expect(calls).toHaveLength(1)
})

test('the editor tag search discards superseded requests and lets users retry or clear', async ({ page }) => {
  const picker = await openPicker(page)
  const input = picker.getByRole('searchbox', { name: 'タグ名・IDで検索' })
  const slowStarted = Promise.withResolvers<void>()
  const releaseSlow = Promise.withResolvers<void>()
  let attempts = 0
  await page.route('**/api/v1/search', async route => {
    const { query } = route.request().postDataJSON()
    if (query === 'slow') {
      slowStarted.resolve()
      await releaseSlow.promise
      return route.fulfill({ json: { hits: [hit(global, 10)], incomplete: true } })
    }
    if (++attempts === 1) return route.fulfill({ status: 503 })
    return route.fulfill({ json: { hits: [], incomplete: false } })
  })
  const canceled = page.waitForEvent('requestfailed', {
    predicate: request => request.url().endsWith('/api/v1/search') && request.postDataJSON().query === 'slow',
  })
  try {
    await input.fill('slow')
    await slowStarted.promise
    await expect(picker.getByRole('status')).toContainText('タグを検索中…')
    await input.fill('latest')
    await canceled
    await expect(picker.getByRole('alert')).toHaveText('タグを検索できませんでした。')
    releaseSlow.resolve()
    await picker.getByRole('button', { name: '再試行' }).click()
    await expect(picker.getByRole('status')).toHaveText('一致する使用可能なタグはありません。')
    await expect(picker.getByRole('checkbox')).toHaveCount(0)
    await picker.getByRole('button', { name: '検索語をクリア' }).click()
    await expect(picker.getByRole('checkbox')).toHaveCount(3)
    await input.press('Escape')
    await expect(page.getByRole('button', { name: 'タグを選択', exact: true })).toBeFocused()
    await page.getByRole('button', { name: 'タグを選択', exact: true }).click()
    await expect(input).toHaveValue('')
    await expect(picker.getByRole('checkbox')).toHaveCount(3)
  } finally {
    releaseSlow.resolve()
  }
})
