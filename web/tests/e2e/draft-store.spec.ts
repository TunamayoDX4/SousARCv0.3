import { expect, test, type Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import type { DraftStore } from '../../src/editor/draftStore.ts'

declare global {
  interface Window {
    draftApi: typeof import('../../src/editor/draftStore.ts')
    store: DraftStore
  }
}

const origin = 'https://drafts.test'
const modules = new Map(['/editor/draftStore.ts', '/publicPath.ts'].map(path => [
  path, stripTypeScriptTypes(readFileSync(new URL('../../src' + path, import.meta.url), 'utf8')),
]))

test.beforeEach(async ({ context }) => {
  await context.route(origin + '/**', async route => {
    const source = modules.get(new URL(route.request().url()).pathname)
    if (source !== undefined) {
      await route.fulfill({ contentType: 'text/javascript', body: source })
    } else {
      await route.fulfill({ contentType: 'text/html', body:
        '<script type="module">import * as api from "/editor/draftStore.ts"; window.draftApi = api;</script>' })
    }
  })
})

async function open(page: Page, owner: string, entry = '/') {
  await page.goto(origin + entry)
  await page.evaluate(async owner => { window.store = await window.draftApi.openDraftStore(owner) }, owner)
}

test('同じオリジンの直下と指定パスで下書きの復元と消去を分ける', async ({ page }) => {
  const entries = ['/', '/sousarcv3/', '/apps/arc/']
  for (const entry of entries) {
    await open(page, 'alice', entry)
    expect(await page.evaluate(() => window.store.candidates('doc'))).toEqual([])
    await page.evaluate(async entry => {
      await window.draftApi.setAuthenticatedDraftOwner('alice')
      await window.store.write('editor', 'doc', entry)
    }, entry)
  }
  for (const entry of entries) {
    await open(page, 'alice', entry)
    // 別の入口から移動するとタブ ID が新しくなるため、復元候補を使う。
    const drafts = await page.evaluate(() => window.store.candidates<string>('doc'))
    expect(drafts.map(draft => draft.value)).toEqual([entry])
    await page.evaluate(() => window.draftApi.forgetOwnerDrafts('alice'))
  }
})

test('同じ文書を独立したタブで変更し、再読み込みと候補一覧から各下書きを復元できる', async ({ page, context }) => {
  await open(page, 'alice')
  await page.evaluate(async () => {
    await window.draftApi.setAuthenticatedDraftOwner('alice')
    await window.store.write('editor-1', 'page-1', { title: '最初' })
    await window.store.write('editor-2', 'page-1', { title: '別の編集タブ' })
    await window.store.write('editor-3', 'page-2', { title: '別の文書' })
  })
  const other = await context.newPage()
  await open(other, 'alice')
  expect(await other.evaluate(() => window.store.read('editor-1'))).toBeNull()
  await other.evaluate(() => window.store.write('editor-1', 'page-1', { title: '別ウィンドウ' }))
  await page.reload()
  await page.evaluate(async () => { window.store = await window.draftApi.openDraftStore('alice') })
  expect(await page.evaluate(() => window.store.read('editor-1'))).toEqual({ title: '最初' })
  const drafts = await page.evaluate(() => window.store.candidates<{ title: string }>('page-1'))
  expect(drafts).toHaveLength(3)
  expect(new Set(drafts.map(draft => draft.candidateId)).size).toBe(3)
  expect(drafts.filter(draft => draft.local).map(draft => draft.value.title).sort()).toEqual(['別の編集タブ', '最初'])
  expect(drafts.at(-1)).toMatchObject({ value: { title: '別ウィンドウ' }, local: false })
  await page.evaluate(() => window.store.remove('editor-1'))
  expect(await other.evaluate(() => window.store.read('editor-1'))).toEqual({ title: '別ウィンドウ' })
})

test('書き込み・削除は要求順で、失敗の後も保存し直せる', async ({ page }) => {
  await open(page, 'alice')
  const statuses = await page.evaluate(async () => {
    const ops = await Promise.allSettled([
      window.store.write('one', 'target', 1), window.store.write('one', 'target', () => 2),
      window.store.write('one', 'target', 3), window.store.remove('one'), window.store.write('one', 'target', 4),
    ])
    return ops.map(op => op.status)
  })
  expect(statuses).toEqual(['fulfilled', 'rejected', 'fulfilled', 'fulfilled', 'fulfilled'])
  expect(await page.evaluate(() => window.store.read('one'))).toBe(4)
})

test('利用者の切替・失効で下書きを消去し、別タブの古い書き込みも拒む', async ({ page, context }) => {
  await open(page, 'alice')
  await page.evaluate(async () => {
    await window.draftApi.setAuthenticatedDraftOwner('alice')
    await window.store.write('a', 'doc', '変更中')
  })
  const other = await context.newPage()
  await open(other, 'alice')
  const cleared = await page.evaluate(async () => {
    let cleared: unknown
    window.addEventListener('sousarc-drafts-cleared', event => { cleared = (event as CustomEvent).detail }, { once: true })
    const purge = window.draftApi.forgetOwnerDrafts('alice')
    const immediately = cleared
    await purge
    await window.draftApi.setAuthenticatedDraftOwner('alice')
    return immediately
  })
  expect(cleared).toBe('alice')
  const stale = await other.evaluate(async () => (await Promise.allSettled([
    window.store.write('a', 'doc', '遅れた入力'), window.store.candidates('doc'),
  ])).map(op => op.status))
  expect(stale).toEqual(['rejected', 'rejected'])
  await page.evaluate(async () => { window.store = await window.draftApi.openDraftStore('alice') })
  expect(await page.evaluate(() => window.store.candidates('doc'))).toEqual([])
  await page.evaluate(async () => {
    await window.store.write('a', 'doc', '利用者切替前')
    await window.draftApi.setAuthenticatedDraftOwner('bob')
    window.store = await window.draftApi.openDraftStore('bob')
    await window.store.write('b', 'doc', '別の利用者')
    await window.draftApi.forgetOwnerDrafts('alice')
  })
  expect(await page.evaluate(() => window.store.read('b'))).toBe('別の利用者')
  await page.evaluate(async () => {
    await window.draftApi.setAuthenticatedDraftOwner(null)
    await window.draftApi.setAuthenticatedDraftOwner('alice')
    window.store = await window.draftApi.openDraftStore('alice')
  })
  expect(await page.evaluate(() => window.store.candidates('doc'))).toEqual([])
  const pending = await page.evaluate(async () => {
    const opening = window.draftApi.openDraftStore('alice')
    const purge = window.draftApi.forgetOwnerDrafts('alice')
    return (await Promise.allSettled([opening, purge])).map(op => op.status)
  })
  expect(pending).toEqual(['rejected', 'fulfilled'])
})

test('同じ利用者が新たにログインすると、期限切れの認証セッションの草稿を破棄する', async ({ page }) => {
  await open(page, 'alice')
  await page.evaluate(async () => {
    await window.draftApi.setAuthenticatedDraftOwner('alice')
    await window.store.write('one', 'doc', '古いセッション')
  })
  await page.reload()
  await page.evaluate(async () => {
    await window.draftApi.setAuthenticatedDraftOwner('alice', true)
    window.store = await window.draftApi.openDraftStore('alice')
  })
  expect(await page.evaluate(() => window.store.candidates('doc'))).toEqual([])
})
