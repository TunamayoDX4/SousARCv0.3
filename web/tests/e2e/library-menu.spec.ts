import { expect, type Locator, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import type { LibraryCommand, LibraryResult } from '../../src/reader/libraryApi.ts'
import { button } from './auth-helpers.ts'
import { startHarness } from './harness.ts'
import {
  article, book, confirmPage, createPath, documentTab, entry, form, header, life, money, pageDialog, pageId, pageOverview,
  pageSummary, pageTitle, read, register, seedTags, snapshot, readerTabList, test, titleField, tree, wire,
} from './editor-library.ts'

test.use({ viewport: { width: 1720, height: 1100 } })

const menuItem = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true })
const branch = (page: Page, title: string) => entry(tree(page), title)

async function choose(page: Page, label: string, sub?: string) {
  const row = menuItem(page, label)
  if (sub) {
    await row.hover()
    await menuItem(page, sub).click()
  } else {
    await row.click()
  }
  await expect(page.getByRole('menu')).toHaveCount(0)
}

async function openAt(page: Page, target: Locator) {
  await target.click({ button: 'right' })
  await expect(page.getByRole('menu').first()).toBeVisible()
}

async function command(page: Page, value: LibraryCommand): Promise<LibraryResult> {
  const bindings = await wire()
  const url = new URL('/api/v1/library/command', page.url())
  const response = await page.request.post(url.href, {
    data: Buffer.from(bindings.encode_write('library', value)),
    headers: { Origin: url.origin, 'Content-Type': 'application/msgpack', 'X-SousARC-CSRF': '1' },
  })
  expect(response.status(), value.action).toBe(200)
  return bindings.decode('libraryResult', await response.body()) as LibraryResult
}

test('右クリックした行を垂直分割で開き、非アクティブな文書ヘッダから水平分割に複製する', async ({ page, library }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  const moneyRow = branch(page, money.title)
  await moneyRow.press('Shift+F10')
  await expect(menuItem(page, '文書を開く')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(moneyRow).toBeFocused()
  await expect(article(page, book.title)).toBeVisible()
  await openAt(page, moneyRow)
  await choose(page, 'リンクのコピー')
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(
    library.url + '/?read=' + encodeURIComponent('sprite-owner/sousarc/sprites-ideas/sprites-culture/sprites-money'))
  await openAt(page, branch(page, money.title))
  await expect(article(page, book.title)).toBeVisible()
  const submenu = menuItem(page, '新しいタブで文書を開く')
  await submenu.hover()
  const split = menuItem(page, '文書を新しい垂直分割ペインで開く')
  await expect(split).toBeEnabled()
  expect(await submenu.evaluate(element => !!element.closest('li')?.querySelector('ul [role="menuitem"]'))).toBe(true)
  await split.click()

  const left = page.locator('[data-reader-pane]').filter({ has: article(page, book.title) })
  const right = page.locator('[data-reader-pane]').filter({ has: article(page, money.title) })
  await expect(right).toHaveAttribute('data-foreground', 'true')
  const original = (await left.boundingBox())!
  expect((await right.boundingBox())!.x).toBeGreaterThan(original.x + original.width - 1)

  const offset = await left.locator('.reader-main').evaluate(body => {
    body.scrollTop = 120
    return body.scrollTop
  })
  await openAt(page, header(left).getByText(book.title, { exact: true }))
  await expect(right).toHaveAttribute('data-foreground', 'true')
  await choose(page, '新しいタブに複製', '新しい水平分割ペインに複製')
  const copies = page.locator('[data-reader-pane]').filter({ has: article(page, book.title) })
  await expect(copies).toHaveCount(2)
  await expect.poll(() => copies.nth(1).locator('.reader-main').evaluate(body => body.scrollTop)).toBe(offset)
  const above = (await copies.nth(0).boundingBox())!
  expect((await copies.nth(1).boundingBox())!.y).toBeGreaterThan(above.y + above.height - 1)

  await openAt(page, article(right, money.title))
  await choose(page, '新しいタブで編集', '現在のペインで編集')
  await documentTab(page.locator('[data-foreground="true"]')).click()
  await titleField(page).fill('保存前のタイトル')
  const active = readerTabList(page.locator('[data-foreground="true"]')).getByRole('tab', { selected: true })
  const editingTab = await active.getAttribute('id')
  await openAt(page, branch(page, money.title))
  await choose(page, '新しいタブで文書を編集', '文書を現在のペインで編集')
  await expect(titleField(page)).toHaveValue('保存前のタイトル')
  await expect(active).toHaveAttribute('id', editingTab!)
  expect((await snapshot(page, money.key)).entry.title).toBe(money.title)
})

test('別WorkShopへのBook貼付けは子孫とタグを複製し、同じ要求の再送・削除・復元でも同一性を保つ', async ({ page, library }) => {
  const source = await seedTags(page, library)
  const { workshop } = await command(page, {
    action: 'create_workshop', request_id: randomUUID(), title: '別の工房', id: 'other-shop',
  })
  const catalogPath = '/api/v1/workshops/' + workshop!.key + '/tree'
  const target = { mode: 'copy' as const, source_key: book.key, workshop_key: workshop!.key, target_key: null }
  const preview = await command(page, { action: 'check_paste', target })
  const paste = { action: 'paste' as const, request_id: randomUUID(), target, revision: preview.revision }
  const result = await command(page, paste)
  expect(await command(page, paste)).toEqual(result)
  expect(result.entry?.key).not.toBe(book.key)
  const copy = await read(page, catalogPath, 'tree')
  const copiedBook = copy.entries.find(row => row.key === result.entry?.key)!
  const copiedLife = copy.entries.find(row => row.title === life.title)!
  expect(copiedLife.parent).toBe(copiedBook.key)
  expect(copiedLife.key).not.toBe(life.key)
  expect((await snapshot(page, copiedLife.key)).body).toEqual((await snapshot(page, life.key)).body)
  const tags = (await read(page, '/api/v1/document-header?key=' + copiedBook.key, 'documentHeader')).tags
  const local = tags.find(tag => tag.scope === 'book')!
  expect(local.parent).toBe(copiedBook.key)
  expect(source.entries.some(row => row.key === local.key)).toBe(false)
  expect(tags.some(tag => tag.scope === 'workshop')).toBe(false)

  async function mark(key: string) {
    const preview = await command(page, { action: 'check_delete', key })
    const remove = { action: 'delete' as const, key, request_id: randomUUID(), revision: preview.revision }
    const deleted = await command(page, remove)
    expect(await command(page, remove)).toEqual(deleted)
  }
  await mark(copiedLife.key)
  await mark(copiedBook.key)
  await library.restart()
  expect((await page.request.get(library.url + '/api/v1/documents/' + copiedBook.key)).status()).toBe(404)
  expect((await read(page, catalogPath, 'tree')).entries.every(row => row.scope === 'global')).toBe(true)
  async function restore(key: string) {
    const trash = await command(page, { action: 'list_deleted', workshop_key: workshop!.key })
    expect(trash.deleted.some(item => item.entry.key === key)).toBe(true)
    await command(page, { action: 'restore', key, request_id: randomUUID(), revision: trash.revision })
  }
  await restore(copiedBook.key)
  expect((await page.request.get(library.url + '/api/v1/documents/' + copiedLife.key)).status()).toBe(404)
  await restore(copiedLife.key)
  expect((await read(page, catalogPath, 'tree')).entries).toEqual(copy.entries)
})

async function backgroundMenu(page: Page) {
  const navigation = page.getByRole('navigation', { name: '文書ナビゲーション' })
  const bounds = (await navigation.boundingBox())!
  await navigation.click({ button: 'right', position: { x: 6, y: bounds.height - 12 } })
  await expect(menuItem(page, '新規文書の作成')).toBeVisible()
}

test('WorkShopを切り替えてPageを切取り・貼付けし、削除済み一覧から同じ文書を復元する', async ({ page, library: _library }) => {
  const shop = (await command(page, {
    action: 'create_workshop', title: '別の工房', id: 'other-shop', request_id: randomUUID(),
  })).workshop!
  const destination = (await command(page, {
    action: 'create_book', workshop_key: shop.key, title: '別の本', id: null, request_id: randomUUID(),
  })).entry!
  const workshopSelector = page.getByRole('combobox', { name: 'WorkShop', exact: true })
  await page.reload()
  await openAt(page, branch(page, 'スプライトの子育て'))
  await choose(page, '文書を編集')
  await documentTab(page).click()
  await titleField(page).fill('移動中の下書き')
  const editId = await readerTabList(page).getByRole('tab', { selected: true }).getAttribute('id')
  await page.getByRole('button', { name: '新しいタブを開く', exact: true }).click()
  const readId = await readerTabList(page).getByRole('tab', { selected: true }).getAttribute('id')
  await openAt(page, branch(page, life.title))
  await choose(page, 'Pageの切取り')
  await workshopSelector.selectOption(shop.key)
  const destinationTree = page.getByRole('list', { name: shop.title + 'の文書ツリー' })
  await openAt(page, entry(destinationTree, destination.title))
  await choose(page, 'Pageの貼付け')
  const moved = entry(destinationTree, life.title)
  await expect(moved).toBeVisible()
  await expect(entry(destinationTree, 'スプライトの子育て')).toBeVisible()
  expect((await snapshot(page, life.key)).entry).toMatchObject({ parent: destination.key, workshop: shop.key, id: life.id })

  await page.locator('#' + editId).click()
  await expect(titleField(page)).toHaveValue('移動中の下書き')
  await expect(workshopSelector).toHaveValue(shop.key)
  await page.getByRole('button', { name: '保存', exact: true }).click()
  await expect(entry(destinationTree, '移動中の下書き')).toBeVisible()
  await page.locator('#' + readId).click()
  await openAt(page, moved)
  await expect(menuItem(page, 'Pageの貼付け')).toHaveCount(0)
  await choose(page, 'Pageの削除')
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText(life.title)
  await dialog.getByRole('button', { name: '削除', exact: true }).click()
  await expect(moved).toHaveCount(0)
  await expect(entry(destinationTree, '移動中の下書き')).toHaveCount(0)
  await backgroundMenu(page)
  await choose(page, '削除済み文書')
  await expect(dialog).toContainText(life.title)
  await dialog.getByRole('button', { name: /復元/ }).click()
  await expect(dialog).toContainText('削除済み文書はありません。')
  await dialog.getByRole('button', { name: '閉じる' }).click()
  await expect(moved).toBeVisible()
  await page.reload()
  await expect(moved).toBeVisible()
  expect((await snapshot(page, life.key)).entry.workshop).toBe(shop.key)
})

test('空の文書ツリーから最初のWorkShop・Book・Book Local Tag・子Pageを作る', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  const dialog = page.getByRole('dialog')
  async function create(kind: string, title: string, id?: string) {
    await choose(page, '新規文書の作成', '新規' + kind + 'の作成')
    await dialog.getByLabel('タイトル').fill(title)
    if (id) await dialog.getByLabel(/^ID/).fill(id)
    if (kind !== 'WorkShop') {
      await dialog.getByRole('textbox', { name: /一言要約/ }).fill(title + 'の紹介')
      await dialog.getByRole('textbox', { name: /概要/ }).fill('**' + title + '** の詳細')
    }
    await dialog.getByRole('button', { name: '作成', exact: true }).click()
    await expect(dialog).toHaveCount(0)
    if (kind !== 'WorkShop') {
      await expect(header(page)).toContainText(title + 'の紹介')
      await expect(page.getByRole('region', { name: '概要', exact: true }).locator('p strong')).toHaveText(title)
    }
  }
  try {
    await register(page, harness.url, 'empty-menu-owner')
    await expect(page.getByText('WorkShopはありません。')).toBeVisible()
    await backgroundMenu(page)
    await menuItem(page, '新規文書の作成').hover()
    await expect(menuItem(page, '新規Bookの作成')).toHaveCount(0)
    await create('WorkShop', '原稿工房', 'manuscripts')
    await expect(page.getByRole('combobox', { name: 'WorkShop', exact: true })).toHaveValue(/.+/)
    await backgroundMenu(page)
    await create('Book', '実験ノート', 'test-book')
    const nav = page.getByRole('list', { name: '原稿工房の文書ツリー' })
    const notebook = entry(nav, '実験ノート')
    await openAt(page, notebook)
    await create('Tag', '共同研究', 'research')
    await expect(header(page)).toContainText('Book Local Tag')

    const writes: string[] = []
    page.on('request', req => {
      if (req.method() === 'POST') writes.push(new URL(req.url()).pathname)
    })
    const tabs = readerTabList(page).getByRole('tab', { includeHidden: true })
    const tabCount = await tabs.count()
    const selected = readerTabList(page).getByRole('tab', { selected: true, includeHidden: true })
    const source = await selected.getAttribute('id')
    const createChild = async () => {
      await openAt(page, notebook)
      await choose(page, '新規文書の作成', '新規Pageの作成')
      const modal = pageDialog(page)
      await expect(modal).toBeVisible()
      await expect(tabs).toHaveCount(tabCount)
      await expect(selected).toHaveAttribute('id', source!)
      return modal
    }
    const discarded = '取り消したページ'
    const modal = await createChild()
    await pageTitle(modal).fill(discarded)
    await expect(button(modal, '作成')).toBeEnabled()
    await page.keyboard.press('Escape')
    await expect(modal).toBeHidden()
    await expect(tabs).toHaveCount(tabCount)
    await expect(selected).toHaveAttribute('id', source!)
    await expect(header(page)).toContainText('共同研究')
    await expect(entry(nav, discarded)).toHaveCount(0)
    expect(writes).toEqual([])

    await createChild()
    await expect(pageTitle(modal)).toHaveValue('')
    const title = '最初のページ'
    const summary = '最初のページの紹介'
    const overview = '**最初のページ** の詳細'
    await pageTitle(modal).fill(title)
    await pageId(modal).fill('first-page')
    await pageSummary(modal).fill(summary)
    await pageOverview(modal).fill(overview)
    const created = await confirmPage(page, title)
    expect(created).toMatchObject({ revision: '1', entry: { kind: 'page', id: 'first-page', title } })
    await expect(tabs).toHaveCount(tabCount + 1)
    await expect(selected).not.toHaveAttribute('id', source!)
    const catalog = await read(page, '/api/v1/workshops/' + created.entry.workshop + '/tree', 'tree')
    const parent = catalog.entries.find(row => row.id === 'test-book')!
    expect(created.entry.parent).toBe(parent.key)
    expect(catalog.entries.some(row => row.title === discarded)).toBe(false)
    expect(writes).toEqual([createPath])
    await button(form(page), '閲覧に戻る').click()
    await expect(header(page)).toContainText(summary)
    await expect(page.getByRole('region', { name: '概要', exact: true }).locator('p strong')).toHaveText(title)
    await expect(entry(nav, title)).toBeVisible()
    await page.reload()
    await expect(entry(nav, '共同研究')).toBeVisible()
    await expect(entry(nav, title)).toBeVisible()
    await backgroundMenu(page)
    await create('WorkShop', '別冊の工房', 'annex')
    const select = page.getByRole('combobox', { name: 'WorkShop', exact: true })
    await expect(select.locator('option:checked')).toHaveText('別冊の工房')
    await expect(page.getByText('文書はありません。')).toBeVisible()
  } finally {
    await harness.close()
  }
})

test('Global TagをBook Local Tagとして複製し、同じBook内のPage複製では表示IDを付け直す', async ({ page, library }) => {
  const original = await seedTags(page, library)
  const global = original.entries.find(row => row.scope === 'global')!
  const nav = page.getByRole('navigation', { name: '文書ナビゲーション' })
  await nav.getByRole('button', { name: 'Tags', exact: true }).click()
  const tagList = nav.getByRole('list', { name: 'タグ一覧' })
  await openAt(page, entry(tagList, global.title))
  await expect(menuItem(page, 'Tagの切取り')).toHaveCount(0)
  await expect(menuItem(page, 'Tagの削除')).toHaveCount(0)
  await expect(menuItem(page, '文書を編集')).toHaveCount(0)
  await choose(page, 'Tagのコピー')
  await nav.getByRole('button', { name: 'WorkShop', exact: true }).click()
  await openAt(page, branch(page, book.title))
  await choose(page, 'Tagの貼付け')

  const path = '/api/v1/workshops/' + original.workshop.key + '/tree'
  await expect.poll(async () => (await read(page, path, 'tree')).entries
    .filter(row => row.kind === 'tag' && row.title === global.title).map(row => row.scope).sort())
    .toEqual(['book', 'global'])
  await openAt(page, branch(page, life.title))
  await choose(page, 'Pageのコピー')
  await backgroundMenu(page)
  await expect(menuItem(page, 'Pageの貼付け')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await openAt(page, branch(page, book.title))
  await choose(page, 'Pageの貼付け')
  await expect(branch(page, life.title)).toHaveCount(2)
  const catalog = await read(page, path, 'tree')
  const copies = catalog.entries.filter(e => e.title === life.title)
  expect(copies[0].key).not.toBe(copies[1].key)
  expect(copies.map(e => e.id)).toEqual([life.id, life.id + '-2'])
  const duplicateChild = catalog.entries.find(e => e.parent === copies[1].key)!
  expect(duplicateChild.title).toBe('スプライトの子育て')
})
