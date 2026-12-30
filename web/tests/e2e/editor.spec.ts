import { expect, type Locator, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import type { EditableBody, SaveReceipt } from '../../src/reader/types.ts'
import { account, button, chooseAccountAction } from './auth-helpers.ts'
import {
  article, book, confirmPage, createPath, documentTab, edit, editPath, editorTitle, entry, form, header, life, money,
  openChildPageDialog, owner, pageId, pageOverview, pageSummary, pageTitle,
  postDocument, read, register, seedTags, snapshot, readerTabList, test, titleField, tree, watchMoveFeedback, wire,
} from './editor-library.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })
const bodyEditor = (container: Page | Locator) => form(container).getByRole('textbox', { name: '本文', exact: true })
const ribbonTab = (editor: Locator, name: string) => editor.getByRole('tab', { name, exact: true })
const relatedDocuments = (container: Page | Locator) => container.getByRole('region', { name: '関連文書', exact: true })
const relatedTitle = (container: Page | Locator, title: string) =>
  relatedDocuments(container).locator('[data-collection-open]').and(container.getByText(title, { exact: true }))

type KeyedNode = {
  type: string; key?: string; anchor?: string; children?: KeyedNode[]
  header?: { metadata: { key: string } }; body?: { rows: KeyedNode[] }; cols?: KeyedNode[]
}
function expectNodeKeys(node: KeyedNode, seen: Set<string>) {
  if (node.type === 'dummy') {
    expect(node).not.toHaveProperty('key')
    return
  }
  const key = node.anchor ?? node.key ?? node.header?.metadata.key ?? ''
  expect(key).toMatch(/^[A-Za-z0-9_-]{11}$/)
  expect(seen.has(key)).toBe(false)
  seen.add(key)
  for (const child of node.children ?? []) expectNodeKeys(child, seen)
  for (const row of node.body?.rows ?? []) expectNodeKeys(row, seen)
  for (const col of node.cols ?? []) expectNodeKeys(col, seen)
}

async function save(page: Page, path: string, container: Page | Locator = page): Promise<SaveReceipt> {
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === 'POST'),
    button(form(container), '保存').click(),
  ])
  expect(response.ok(), '保存 HTTP ' + response.status()).toBe(true)
  const receipt = (await wire()).decode('saveReceipt', await response.body()) as SaveReceipt
  await expect(form(container).locator('footer').getByRole('status')).toContainText('作業版 ' + receipt.revision)
  return receipt
}

async function create(page: Page, title: string) {
  const dialog = await openChildPageDialog(page)
  await pageTitle(dialog).fill(title)
  return confirmPage(page, title)
}

async function view(container: Page | Locator, title: string) {
  await button(form(container), '閲覧に戻る').click()
  await expect(header(container).getByText(title, { exact: true })).toBeVisible()
  await expect(article(container, title)).toHaveAttribute('aria-busy', 'false')
}

async function clickRightMargin(block: Locator) {
  await block.scrollIntoViewIfNeeded()
  const box = (await block.boundingBox())!
  await block.page().mouse.click(box.x + box.width + 3, box.y + box.height / 2)
}

// Select a single rendered textblock even if it wraps. All mutations then use native keyboard input.
async function selectContents(block: Locator) {
  await block.click()
  await block.evaluate(element => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const selection = getSelection()!
    selection.removeAllRanges()
    selection.addRange(range)
  })
}
async function replaceText(block: Locator, value: string) {
  await selectContents(block)
  await block.page().keyboard.insertText(value)
  await expect(block).toHaveText(value)
}

async function search(page: Page, query: string) {
  const search = page.getByRole('search')
  await search.getByRole('searchbox').fill(query)
  await button(search, 'Search').click()
  const results = page.getByRole('region', { name: '検索結果' })
  await expect(results).toHaveAttribute('aria-busy', 'false')
  return results
}

async function splitLifeAndBook(page: Page, side: 'right' | 'bottom' = 'right') {
  await page.setViewportSize({ width: 1600, height: 900 })
  await entry(tree(page), life.title).dblclick()
  await button(page, '新しいタブを開く').click()
  await entry(tree(page), book.title).dblclick()
  const source = page.locator('#reader-tab-2')
  const target = page.locator('.reader-main:visible')
  const from = (await source.boundingBox())!
  const to = (await target.boundingBox())!
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
  await page.mouse.down()
  const x = side === 'right' ? to.width - 2 : to.width / 2
  const y = side === 'bottom' ? to.height - 2 : to.height / 2
  await page.mouse.move(to.x + x, to.y + y, { steps: 8 })
  await expect(page.locator(`[data-reader-drop="${side}"]`)).toBeVisible()
  await page.mouse.up()
  const left = page.locator('[data-reader-pane]').filter({ has: page.locator('#reader-tab-1') })
  const right = page.locator('[data-reader-pane]').filter({ has: source })
  await expect(page.getByRole('tabpanel')).toHaveCount(2)

  return { lifePane: left, bookPane: right }
}

test('Book と Page の子を発火元のペインに開き、親・階層・検索を更新する', async ({ page, library }) => {
  const { lifePane: left, bookPane: right } = await splitLifeAndBook(page)
  let parent = book
  let parentPath = owner + '/sousarc/' + book.id
  for (const [index, id] of ['field-notes', 'night-notes'].entries()) {
    const title = ['採集記録', '夜間観察'][index]
    const root = title + 'の本文見出し'
    const summary = title + 'の要約'
    const overview = '**' + title + '** の概要'
    const tabs = readerTabList(right).getByRole('tab', { includeHidden: true })
    const parentTabId = await readerTabList(right).getByRole('tab', { selected: true }).getAttribute('id')
    const dialog = await openChildPageDialog(page, right)
    await expect(tabs).toHaveCount(index + 1)
    await expect(readerTabList(right).getByRole('tab', { selected: true, includeHidden: true })).toHaveAttribute('id', parentTabId!)
    await expect(button(dialog, '作成')).toBeDisabled()
    await pageTitle(dialog).fill(title)
    await pageId(dialog).fill(id)
    await pageSummary(dialog).fill(summary)
    await pageOverview(dialog).fill(overview)
    const created = await confirmPage(page, title, right)
    expect(created).toMatchObject({ revision: '1', entry: { kind: 'page', parent: parent.key, id, title } })
    const initial = await snapshot(page, created.entry.key)
    expect(initial).toMatchObject({ revision: '1', short_summary: summary, overview_markdown: overview })
    expect(initial.body).not.toBeNull()
    const initialBody = initial.body!
    expect(initialBody.schema_version).toBe(10)
    expect(initialBody['doc-root']).toMatchObject({
      type: 'section', heading: { level: 1, title: '本文' },
      children: [{ type: 'paragraph', children: [] }],
    })
    expectNodeKeys(initialBody['doc-root'], new Set())
    await expect(tabs).toHaveCount(index + 2)
    const childTabId = await readerTabList(right).getByRole('tab', { selected: true }).getAttribute('id')
    expect(parentTabId).toBeTruthy()
    expect(childTabId).toBeTruthy()
    expect(childTabId).not.toBe(parentTabId)
    await right.locator('#' + parentTabId).click()
    await expect(article(right, parent.title)).toBeVisible()
    await right.locator('#' + childTabId).click()
    await expect(editorTitle(right)).toHaveText(title)
    await replaceText(bodyEditor(right).locator('h1'), root)
    const saved = await save(page, editPath(created.entry.key), right)
    expect(saved).toEqual({ revision: '2', entry: created.entry })
    await expect(readerTabList(right).getByRole('tab', { selected: true })).toHaveAttribute('id', childTabId!)
    await view(right, title)
    parentPath += '/' + id
    await expect(header(right).getByRole('navigation')).toHaveText(parentPath)
    await expect(header(right)).toContainText(summary)
    await expect(right.getByRole('region', { name: '概要', exact: true }).locator('strong').filter({ hasText: title })).toHaveText(title)
    await expect(article(right, title).getByRole('heading', { level: 1 })).toHaveText(root)
    const parentBranch = entry(tree(page), parent.title).locator('..')
    // The parent and child must be immediate tree levels, including the grandchild on the second save.
    await expect(parentBranch.locator(':scope > ul > li > .reader-entry').filter({ hasText: id })).toHaveCount(1)
    await expect(article(left, life.title)).toBeVisible()
    await expect(readerTabList(left).getByRole('tab')).toHaveCount(1)
    parent = { key: created.entry.key, title, id }
  }
  const query = '夜間観察の本文見出し'
  const results = await search(page, query)
  await entry(results, parent.title).click()
  await expect(article(right, parent.title).getByRole('heading', { level: 1, name: query })).toBeInViewport()
  await library.reindex(owner)
  await page.reload()
  await entry(await search(page, query), parent.title).click()
  await expect(article(right, parent.title)).toBeVisible()
})

test('六点ノブで枝・Book・Local Tagを並べ替え、開いた一覧と再起動後の順序に反映する', async ({ page, library }) => {
  await page.setViewportSize({ width: 1440, height: 1000 })
  await seedTags(page, library, 'tree-order')
  const nav = tree(page)
  const grip = (name: string) => nav.getByRole('button', { name: name + 'の並べ替え', exact: true })
  const culture = 'スプライトの文化'
  const bookTag = 'スプライトの設定'
  const rootTitles = nav.locator(':scope > li > .reader-entry strong')
  const bookTitles = entry(nav, book.title).locator('..').locator(':scope > ul > li > .reader-entry strong')
  const move = async (action: () => Promise<void>) => {
    const [response] = await Promise.all([page.waitForResponse(r => r.url().endsWith('/tree/reorder')), action()])
    expect(response.status()).toBe(204)
  }
  await expect(rootTitles).toHaveText([book.title, '資料集', '共有タグ', '索引タグ', '公開タグ'])
  await expect(grip('公開タグ')).toBeDisabled()
  await expect(grip('スプライトの子育て')).toBeVisible()
  await move(() => grip('資料集').press('Alt+ArrowUp'))
  await expect(rootTitles.first()).toHaveText('資料集')
  await move(() => grip('索引タグ').press('Alt+ArrowUp'))
  await expect(rootTitles).toHaveText(['資料集', book.title, '索引タグ', '共有タグ', '公開タグ'])
  await move(() => grip('資料タグ').press('Alt+ArrowUp'))
  await expect(bookTitles).toHaveText([life.title, culture, '資料タグ', bookTag])
  const footer = page.getByRole('region', { name: '子ページ・タグ', exact: true })
  const footerTitles = footer.locator('[data-collection-open]')
  await expect(footerTitles).toHaveText([life.title, culture, '資料タグ', bookTag])
  await move(() => footer.getByRole('button', { name: bookTag + 'の並べ替え', exact: true }).press('Alt+ArrowUp'))
  await expect(bookTitles).toHaveText([life.title, culture, bookTag, '資料タグ'])
  await expect(footerTitles).toHaveText([life.title, culture, bookTag, '資料タグ'])
  await move(() => footer.getByRole('button', { name: bookTag + 'の並べ替え', exact: true }).press('Alt+ArrowDown'))
  await expect(footerTitles).toHaveText([life.title, culture, '資料タグ', bookTag])

  await page.getByRole('button', { name: /^詳細検索/ }).click()
  const settings = page.getByRole('dialog', { name: '詳細検索' })
  await settings.getByLabel('並び順').selectOption('tree')
  await button(settings, '設定を閉じる').click()
  const hits = await search(page, 'sprites-')
  const matches = hits.locator('.reader-link strong').filter({ hasText: /^(スプライトの生態|スプライトの文化)$/ })
  await expect(matches).toHaveText([life.title, culture])
  await button(nav, life.title + 'を折りたたむ').click()
  const from = (await grip(culture).boundingBox())!
  const to = (await entry(nav, life.title).boundingBox())!
  await move(async () => {
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
    await page.mouse.down()
    await page.mouse.move(to.x + to.width / 2, to.y + 2, { steps: 10 })
    await page.mouse.up()
  })
  await expect(bookTitles).toHaveText([culture, life.title, '資料タグ', bookTag])
  await expect(matches).toHaveText([culture, life.title])
  await expect(button(nav, life.title + 'を展開する')).toBeVisible()

  await entry(nav, '共有タグ').dblclick()
  const related = relatedDocuments(page).locator('[data-collection-open]')
  await expect(related).toHaveText([book.title, culture, life.title])
  await move(() => grip(culture).press('Alt+ArrowDown'))
  await expect(related).toHaveText([book.title, life.title, culture])
  await button(page, 'Tags').click()
  const tags = page.getByRole('list', { name: 'タグ一覧' })
  await expect(tags.locator('.reader-entry strong')).toHaveText(['資料タグ', bookTag, '索引タグ', '共有タグ', '公開タグ'])
  await expect(tags.getByRole('button', { name: /の並べ替え$/ })).toHaveCount(0)
  await library.restart()
  await page.reload()
  await button(page, 'WorkShop').click()
  await expect(rootTitles).toHaveText(['資料集', book.title, '索引タグ', '共有タグ', '公開タグ'])
  await expect(bookTitles).toHaveText([life.title, culture, '資料タグ', bookTag])
  await expect(related).toHaveText([book.title, life.title, culture])
})

test('別画面との並べ替え競合で最新順を読み直し、編集中の入力を保つ', async ({ page, library }) => {
  const other = await page.context().newPage()
  try {
    await other.goto(library.url)
    const culture = 'スプライトの文化'
    const grip = (window: Page) => tree(window).getByRole('button', { name: culture + 'の並べ替え', exact: true })
    let posts = 0
    other.on('request', r => { if (r.method() === 'POST' && /\/tree\/(reorder|move-page)$/.test(r.url())) posts++ })
    await other.setViewportSize({ width: 390, height: 340 })
    await button(other.getByRole('contentinfo'), 'ナビゲーションを開く').click()
    // 指を動かせないままでも、ナビの端に保持すると下の行までたどれる。
    const scroller = other.locator('.reader-nav-body')
    const lifeGrip = tree(other).getByRole('button', { name: life.title + 'の並べ替え', exact: true })
    await lifeGrip.scrollIntoViewIfNeeded()
    const start = await scroller.evaluate(node => node.scrollTop)
    const handle = (await lifeGrip.boundingBox())!
    const area = (await scroller.boundingBox())!
    const touch = await other.context().newCDPSession(other)
    try {
      await touch.send('Emulation.setTouchEmulationEnabled', { enabled: true })
      await touch.send('Input.dispatchTouchEvent', { type: 'touchStart',
        touchPoints: [{ x: handle.x + handle.width / 2, y: handle.y + handle.height / 2 }] })
      await touch.send('Input.dispatchTouchEvent', { type: 'touchMove',
        touchPoints: [{ x: area.x + area.width / 2, y: area.y + area.height - 5 }] })
      await expect.poll(() => scroller.evaluate(node => node.scrollTop)).toBeGreaterThan(start)
      await touch.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] })
    } finally {
      await touch.send('Emulation.setTouchEmulationEnabled', { enabled: false })
      await touch.detach()
    }
    await other.setViewportSize({ width: 390, height: 844 })
    await expect(grip(other)).toBeInViewport()
    const disclosure = button(tree(other), culture + 'を折りたたむ')
    await disclosure.click()
    await expect(tree(other).getByText(money.title, { exact: true })).toHaveCount(0)
    const from = (await grip(other).boundingBox())!
    const to = (await entry(tree(other), life.title).boundingBox())!
    for (const cancellation of ['escape', 'outside']) {
      await other.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
      await other.mouse.down()
      await other.mouse.move(to.x + to.width / 2, to.y + 2, { steps: 6 })
      if (cancellation === 'escape') await other.keyboard.press('Escape')
      else await other.mouse.move(2, 2, { steps: 4 })
      await other.mouse.up()
    }
    await edit(page)
    await titleField(page).fill('書きかけのタイトル')
    const { diagnostics, dialogs } = watchMoveFeedback(page)
    for (const [window, status] of [[other, 204], [page, 409]] as const) {
      const [response] = await Promise.all([
        window.waitForResponse(r => r.url().endsWith('/tree/reorder')),
        grip(window).press('Alt+ArrowUp'),
      ])
      expect(response.status()).toBe(status)
      if (status === 409) expect(await response.body()).toHaveLength(0)
      const children = entry(tree(window), book.title).locator('..').locator(':scope > ul > li > .reader-entry strong')
      await expect(children.first()).toHaveText(culture)
    }
    expect(posts).toBe(1)
    await expect.poll(() => diagnostics.length).toBeGreaterThan(0)
    expect(diagnostics).not.toContain('unexpected')
    expect(dialogs()).toBe(0)
    await expect(page.getByRole('alert')).toHaveCount(0)
    await expect(titleField(page)).toHaveValue('書きかけのタイトル')
    expect((await snapshot(page, book.key)).revision).toBe('0')
  } finally {
    await other.close()
  }
})

test('7件の原本文書を既存のタブで編集し、タイトルだけ変更しても全ノードのキーと本文を保持する', async ({ page, library }) => {
  const { entry: root } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  const catalog = await read(page, '/api/v1/workshops/' + root.workshop + '/tree', 'tree')
  const originals = catalog.entries.filter(e => e.kind !== 'tag')
  expect(originals).toHaveLength(7)
  for (const original of originals) {
    await test.step(original.title, async () => {
      await entry(tree(page), original.title).dblclick()
      const before = await snapshot(page, original.key)
      expect(before.revision).toBe('0')
      expectNodeKeys(before.body!['doc-root'], new Set())
      const heading = before.body!['doc-root'].heading.title
      await edit(page, '基本')
      await expect(editorTitle(page)).toHaveText(original.title)
      await expect(bodyEditor(page).locator('h1')).toHaveText(heading)
      // Force an actual WYSIWYG round trip before saving the metadata change.
      await bodyEditor(page).locator('h1').click()
      await page.keyboard.press('End')
      await page.keyboard.insertText('追記')
      await page.keyboard.press('Control+z')
      await expect(bodyEditor(page).locator('h1')).toHaveText(heading)
      const title = '改訂 ' + original.title
      await documentTab(page).click()
      await titleField(page).fill(title)
      expect((await save(page, editPath(original.key))).revision).toBe('1')
      await view(page, title)
      await expect(readerTabList(page).getByRole('tab')).toHaveCount(1)
      await expect(entry(tree(page), title)).toHaveAttribute('aria-current', 'page')
      await expect(article(page, title).getByRole('heading', { level: 1 })).toHaveText(heading)
      expect((await snapshot(page, original.key)).body).toEqual(before.body)
      // Change just the root heading so the second write carries the entire keyed SSDF tree.
      await edit(page, '基本')
      const expected = structuredClone(before.body!)
      expected['doc-root'].heading.title = '新見出し ' + heading
      await replaceText(bodyEditor(page).locator('h1'), expected['doc-root'].heading.title)
      expect((await save(page, editPath(original.key))).revision).toBe('2')
      expect((await snapshot(page, original.key)).body).toEqual(expected)
      await view(page, title)
      await expect(article(page, title).getByRole('heading', { level: 1 })).toHaveText(expected['doc-root'].heading.title)
    })
  }
  await library.reindex(owner)
  await entry(await search(page, '改訂 ' + life.title), '改訂 ' + life.title).click()
  await expect(article(page, '改訂 ' + life.title)).toBeVisible()
})

test('別ペインで開いた検索結果とタグの関連一覧に改名を反映する', async ({ page, library }) => {
  const { lifePane: left, bookPane: right } = await splitLifeAndBook(page)
  await left.getByRole('tabpanel').focus()
  const results = await search(page, book.id)
  await expect(entry(results, book.title)).toBeVisible()
  const updated = '改訂スプライト設定'
  await edit(right)
  await titleField(right).fill(updated)
  await save(page, editPath(book.key), right)
  await expect(entry(results, updated)).toBeVisible()
  await expect(entry(results, book.title)).toHaveCount(0)
  await view(right, updated)
  await left.getByRole('tabpanel').focus()
  await entry(tree(page), 'スプライトの設定').dblclick()
  await expect(relatedTitle(left, updated)).toBeVisible()
  await edit(right)
  const finalTitle = '決定版スプライト設定'
  await titleField(right).fill(finalTitle)
  await save(page, editPath(book.key), right)
  await expect(relatedTitle(left, finalTitle)).toBeVisible()
  await expect(relatedTitle(left, updated)).toHaveCount(0)
  await view(right, finalTitle)
  await relatedTitle(left, finalTitle).click()
  await expect(header(left).getByText(finalTitle, { exact: true })).toBeVisible()
  expect(new URL(page.url()).origin).toBe(library.url)
})

test('両スコープの Local Tag のタイトルと本文を保存し、付与タグと関連 Book をたどる', async ({ page, library }) => {
  await seedTags(page, library)
  for (const [name, scope] of [['スプライトの設定', 'Book Local Tag'], ['共有タグ', 'WorkShop Local Tag']]) {
    await header(page).getByRole('list', { name: '付与タグ' }).getByRole('button', { name: name + ' ' + scope }).click()
    await expect(header(page).getByText(scope, { exact: true })).toBeVisible()
    const key = (await page.locator('.reader-main:visible').getAttribute('data-entry-key'))!
    expect((await snapshot(page, key)).body).toBeNull()
    await edit(page, '基本')
    await expect(button(form(page), '本文を追加')).toBeVisible()
    await expect(titleField(page)).toHaveCount(0)
    await documentTab(page).click()
    const title = name + '改訂'
    await titleField(page).fill(title)
    await save(page, editPath(key))
    expect((await snapshot(page, key)).body).toBeNull()
    await ribbonTab(form(page), '基本').click()
    await button(form(page), '本文を追加').click()
    await replaceText(bodyEditor(page).locator('h1'), 'タグの見出し')
    await replaceText(bodyEditor(page).locator('p'), 'タグ本文 ' + name)
    expect((await save(page, editPath(key))).revision).toBe('2')
    await view(page, title)
    await expect(article(page, title).getByText('タグ本文 ' + name, { exact: true })).toBeVisible()
    await button(page.getByRole('navigation', { name: '文書ナビゲーション' }), 'Tags').click()
    await expect(entry(page.getByRole('list', { name: 'タグ一覧' }), title)).toBeVisible()
    await relatedTitle(page, book.title).click()
    await expect(header(page).getByRole('list', { name: '付与タグ' }).getByRole('button', { name: title + ' ' + scope })).toBeVisible()
  }
  await entry(await search(page, '共有タグ改訂'), '共有タグ改訂').click()
  await expect(article(page, '共有タグ改訂')).toBeVisible()
})

test('Global Tag と別所有者の文書を権威サーバーで保護する', async ({ page, browser, library }) => {
  await seedTags(page, library)
  const before = await snapshot(page, book.key)
  await header(page).getByRole('button', { name: '公開タグ Global Tag' }).click()
  await expect(header(page).getByText('Global Tag', { exact: true })).toBeVisible()
  await expect(header(page).locator('button:enabled').filter({ hasText: /^(子ページ作成|編集)$/ })).toHaveCount(0)
  const globalKey = (await page.locator('.reader-main:visible').getAttribute('data-entry-key'))!
  const stranger = await browser.newPage({ ignoreHTTPSErrors: true })
  try {
    await register(stranger, library.url, 'other-reader')
    for (const [requester, key] of [[page, globalKey], [stranger, book.key]] as const) {
      const get = await requester.request.get(library.url + editPath(key))
      const denied = key === globalKey ? 403 : 404
      expect(get.status()).toBe(denied)
      expect(await postDocument(requester, editPath(key), 'update', {
        request_id: randomUUID(), base_revision: '0', title: '権限のない変更',
      })).toBe(denied)
      expect(await postDocument(requester, createPath, 'create', {
        request_id: randomUUID(), parent_key: key, id: 'denied-page', title: '権限のない作成', body: before.body,
      })).toBe(denied)
    }
    expect((await read(page, '/api/v1/document-header?key=' + globalKey, 'documentHeader')).entry.title).toBe('公開タグ')
    expect(await snapshot(page, book.key)).toEqual(before)
    const catalog = await read(page, '/api/v1/workshops/' + before.entry.workshop + '/tree', 'tree')
    expect(catalog.entries.some(e => e.id === 'denied-page')).toBe(false)
  } finally {
    await stranger.close()
  }
})

async function stored(page: Page) {
  await expect(form(page).locator('footer').getByRole('status')).toContainText('端末に下書き保存済み')
}
function draftCount(page: Page) {
  return page.evaluate(async () => {
    const dbName = 'sousarc.editor.drafts'
    if (!(await indexedDB.databases()).some(db => db.name === dbName)) return 0
    return new Promise<number>((resolve, reject) => {
      const open = indexedDB.open(dbName)
      open.onerror = () => reject(open.error)
      open.onsuccess = () => {
        const db = open.result
        const count = db.transaction('drafts').objectStore('drafts').count()
        count.onerror = () => reject(count.error)
        count.onsuccess = () => resolve(count.result)
        db.close()
      }
    })
  })
}

async function restoreCandidate(page: Page) {
  await form(page).locator('summary').filter({ hasText: 'この端末の別の下書き' }).click()
  await button(form(page), 'この下書きを開く').click()
}

test('390pxで作成を取り消すとタブも新規Pageも増えず、再度開いてから作成できる', async ({ page, library }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const posts: string[] = []
  page.on('request', req => {
    if (req.method() === 'POST' && new URL(req.url()).pathname === createPath) posts.push(req.url())
  })
  const parentTab = readerTabList(page).getByRole('tab', { selected: true })
  const parentTabId = await parentTab.getAttribute('id')
  const dialog = await openChildPageDialog(page)
  const cancelled = '作成せずに閉じるページ'
  await pageTitle(dialog).fill(cancelled)
  await pageId(dialog).fill('cancelled-notes')
  await pageSummary(dialog).fill('取り消す要約')
  await pageOverview(dialog).fill('取り消す概要')
  const submit = button(dialog, '作成')
  await expect(submit).toBeEnabled()
  await submit.scrollIntoViewIfNeeded()
  await expect(submit).toBeInViewport()
  expect(await dialog.evaluate(node => node.getBoundingClientRect().width)).toBeLessThanOrEqual(390)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
  await expect(readerTabList(page).getByRole('tab')).toHaveCount(1)
  await expect(parentTab).toHaveAttribute('id', parentTabId!)
  await expect(article(page, book.title)).toBeVisible()
  expect(posts).toEqual([])
  await expect.poll(() => draftCount(page)).toBe(0)

  await openChildPageDialog(page)
  for (const field of [pageTitle(dialog), pageId(dialog), pageSummary(dialog), pageOverview(dialog)]) {
    await expect(field).toHaveValue('')
  }
  const title = '狭幅から作る観察ノート'
  await pageTitle(dialog).fill(title)
  const created = await confirmPage(page, title)
  expect(created.entry).toMatchObject({ parent: book.key, id: null, title })
  await expect(readerTabList(page).getByRole('tab')).toHaveCount(2)
  expect(posts).toEqual([library.url + createPath])
  const catalog = await read(page, '/api/v1/workshops/' + created.entry.workshop + '/tree', 'tree')
  expect(catalog.entries.filter(row => row.title === cancelled || row.id === 'cancelled-notes')).toEqual([])
})

test('再読み込み・閲覧に戻った後・タブを閉じた後に編集の下書きを復元し、ログアウト後に消去する', async ({ page, library }) => {
  const posts: string[] = []
  page.on('request', req => {
    const path = new URL(req.url()).pathname
    if (req.method() === 'POST' && (path === createPath || path.endsWith('/edit'))) posts.push(path)
  })
  await entry(tree(page), money.title).dblclick()
  const before = await snapshot(page, money.key)
  await edit(page)
  const title = '未保存の観察ノート'
  const body = '未確定の観察本文'
  const paragraph = bodyEditor(page).locator('p').first()
  await titleField(page).fill(title)
  await ribbonTab(form(page), '基本').click()
  await replaceText(paragraph, body)
  await stored(page)
  await page.reload()
  await expect(editorTitle(page)).toHaveText(title)
  await expect(paragraph).toHaveText(body)
  await view(page, money.title)
  await expect(entry(tree(page), title)).toHaveCount(0)
  await edit(page)
  await expect(titleField(page)).toHaveValue(money.title)
  await restoreCandidate(page)
  await expect(editorTitle(page)).toHaveText(title)
  await ribbonTab(form(page), '基本').click()
  await expect(paragraph).toHaveText(body)
  await view(page, money.title)

  await entry(tree(page), life.title).dblclick()
  await edit(page)
  await titleField(page).fill('閉じたタブの草稿')
  await stored(page)
  await readerTabList(page).getByRole('tab', { selected: true }).press('Delete')
  await expect(form(page)).toHaveCount(0)
  await entry(tree(page), life.title).dblclick()
  await edit(page)
  await restoreCandidate(page)
  await expect(editorTitle(page)).toHaveText('閉じたタブの草稿')
  await stored(page)
  await view(page, life.title)

  const closing = await page.context().newPage()
  await closing.goto(library.url)
  await edit(closing)
  await titleField(closing).fill('閉じたブラウザタブの書名')
  await stored(closing)
  await closing.close()
  await entry(tree(page), book.title).dblclick()
  await edit(page)
  await restoreCandidate(page)
  await expect(editorTitle(page)).toHaveText('閉じたブラウザタブの書名')
  const second = await page.context().newPage()
  await second.goto(library.url)
  expect(await draftCount(second)).toBeGreaterThan(0)
  await chooseAccountAction(second, 'ログアウト')
  await expect(account(page).getByRole('heading', { name: 'ログイン' })).toBeVisible()
  await expect.poll(() => draftCount(page)).toBe(0)
  await account(page).getByLabel('利用者 ID').fill(owner)
  await button(account(page), 'ログイン').click()
  await expect(tree(page)).toBeVisible()
  await entry(tree(page), life.title).dblclick()
  await edit(page)
  await expect(titleField(page)).toHaveValue(life.title)
  await expect(form(page)).not.toContainText('この端末の別の下書き')
  await view(page, life.title)
  await entry(tree(page), money.title).dblclick()
  await edit(page)
  await expect(titleField(page)).toHaveValue(money.title)
  await ribbonTab(form(page), '基本').click()
  await expect(paragraph).not.toHaveText(body)
  await expect(form(page)).not.toContainText('この端末の別の下書き')
  await view(page, money.title)
  await entry(tree(page), book.title).dblclick()
  const dialog = await openChildPageDialog(page)
  await expect(pageTitle(dialog)).toHaveValue('')
  await expect(dialog).not.toContainText('この端末の別の下書き')
  await page.keyboard.press('Escape')
  expect(await snapshot(page, money.key)).toEqual(before)
  expect(posts).toEqual([])
})

test('同一利用者の別ブラウザタブで競合した変更を確認し、最新版に適用する', async ({ page, library }) => {
  const second = await page.context().newPage()
  await second.goto(library.url)
  await edit(page)
  await edit(second, '基本')
  const localH1 = '別タブで書いた本文見出し'
  await replaceText(bodyEditor(second).locator('h1'), localH1)
  const title = '最初に保存した書名'
  await titleField(page).fill(title)
  await save(page, editPath(book.key))
  const [conflict] = await Promise.all([
    second.waitForResponse(r => r.request().method() === 'POST' && new URL(r.url()).pathname === editPath(book.key)),
    button(form(second), '保存').click(),
  ])
  expect(conflict.status()).toBe(409)
  await expect(bodyEditor(second).locator('h1')).toHaveText(localH1)
  await button(form(second), '最新版を確認').click()
  await expect(second.getByRole('region', { name: 'サーバーの最新版' })).toContainText(title)
  expect((await snapshot(page, book.key)).body!['doc-root'].heading.title).toBe('スプライトの設定')
  await button(form(second), '自分の変更を最新版に適用').click()
  await expect(editorTitle(second)).toHaveText(title)
  expect((await save(second, editPath(book.key))).revision).toBe('2')
  await view(second, title)
  await expect(article(second, title).getByRole('heading', { level: 1 })).toHaveText(localH1)
  await view(page, title)
  await page.reload()
  await expect(article(page, title).getByRole('heading', { level: 1 })).toHaveText(localH1)
})

test('作成の二重送信を防ぎ、応答喪失後と再読み込み後に同じバイト列を再送する', async ({ page, library }) => {
  const dialog = await openChildPageDialog(page)
  const title = '再送する子ページ'
  const summary = '応答を失う前の要約'
  const overview = '# 応答を失う前の概要'
  await pageTitle(dialog).fill(title)
  await pageId(dialog).fill('retry-notes')
  await pageSummary(dialog).fill(summary)
  await pageOverview(dialog).fill(overview)

  let posts = 0
  const attempts = Array.from({ length: 3 }, () => Promise.withResolvers<{ bytes: Buffer; receipt: SaveReceipt }>())
  const deliverFirst = Promise.withResolvers<void>()
  await page.route(library.url + createPath, async route => {
    const attempt = posts++
    try {
      const response = await route.fetch()
      expect(response.ok()).toBe(true)
      const receipt = (await wire()).decode('saveReceipt', await response.body()) as SaveReceipt
      attempts[attempt]?.resolve({ bytes: route.request().postDataBuffer()!, receipt })
      if (attempt === 0) await deliverFirst.promise
      if (attempt < 2) await route.abort('connectionreset')
      else await route.fulfill({ response })
    } catch (error) {
      attempts[attempt]?.reject(error)
      throw error
    }
  })

  const submit = button(dialog, '作成')
  const retry = dialog.getByRole('button', { name: /再試行/ })
  const tabs = readerTabList(page).getByRole('tab', { includeHidden: true })
  try {
    await submit.dblclick()
    await attempts[0].promise
    await expect(tabs).toHaveCount(1)
    expect(posts).toBe(1)
  } finally {
    deliverFirst.resolve()
  }
  const first = await attempts[0].promise
  expect(first.bytes.length).toBeGreaterThan(0)
  expect(first.receipt).toMatchObject({ revision: '1', entry: { title, parent: book.key, id: 'retry-notes' } })
  await expect(retry).toBeEnabled()
  await expect(tabs).toHaveCount(1)
  await retry.click()
  expect(await attempts[1].promise).toEqual(first)
  await expect(retry).toBeEnabled()

  await page.reload()
  const open = button(header(page), '子ページ作成')
  const currentTitle = editorTitle(page)
  await expect(dialog.or(open).or(currentTitle).first()).toBeVisible()
  if (posts === 2 && !(await dialog.isVisible()) && !(await currentTitle.isVisible())) await open.click()
  if (posts === 2 && await dialog.isVisible()) {
    await expect(retry.or(currentTitle).first()).toBeVisible()
    if (await retry.isVisible()) await retry.click()
  }
  await expect.poll(() => posts).toBe(3)
  expect(await attempts[2].promise).toEqual(first)
  await expect(dialog).toBeHidden()
  await expect(currentTitle).toHaveText(title)
  await expect(tabs).toHaveCount(2)
  await expect(entry(tree(page), title)).toHaveCount(1)
  expect(posts).toBe(3)
  const { receipt } = first
  const saved = await snapshot(page, receipt.entry.key)
  expect(saved).toMatchObject({ revision: '1', short_summary: summary, overview_markdown: overview })
  const catalog = await read(page, '/api/v1/workshops/' + receipt.entry.workshop + '/tree', 'tree')
  expect(catalog.entries.filter(e => e.parent === book.key && (e.title === title || e.id === 'retry-notes')))
    .toEqual([receipt.entry])
})

test('編集の保存応答を待つ間のタイトルと本文の追記は、次の版に保存する', async ({ page, library }) => {
  const title = '追記する子ページ'
  const created = await create(page, title)
  const path = editPath(created.entry.key)
  const paragraph = bodyEditor(page).locator('p')
  const submitted = '先に送った本文'
  await replaceText(paragraph, submitted)
  const committed = Promise.withResolvers<void>()
  const deliver = Promise.withResolvers<void>()
  await page.route(library.url + path, async route => {
    try {
      const response = await route.fetch()
      expect(response.ok()).toBe(true)
      committed.resolve()
      await deliver.promise
      await route.fulfill({ response })
    } catch (error) {
      committed.reject(error)
      throw error
    }
  }, { times: 1 })
  const later = '応答待ちに書いた本文'
  const laterTitle = '追記後の書名'
  const firstSave = page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === 'POST')
  try {
    await button(form(page), '保存').click()
    await committed.promise
    await replaceText(paragraph, later)
    await documentTab(page).click()
    await titleField(page).fill(laterTitle)
    const before = await snapshot(page, created.entry.key)
    expect(before.revision).toBe('2')
    expect(before.entry.title).toBe(title)
    expect(JSON.stringify(before.body)).toContain(submitted)
    expect(JSON.stringify(before.body)).not.toContain(later)
  } finally {
    deliver.resolve()
  }
  const response = await firstSave
  expect((await wire()).decode('saveReceipt', await response.body())).toEqual({ revision: '2', entry: created.entry })
  await expect(editorTitle(page)).toHaveText(laterTitle)
  await ribbonTab(form(page), '基本').click()
  await expect(paragraph).toHaveText(later)
  await expect(form(page).locator('footer').getByRole('status')).toContainText('サーバーに未保存')
  await expect(entry(tree(page), title)).toHaveCount(1)
  expect((await save(page, path)).revision).toBe('3')
  await view(page, laterTitle)
  await expect(article(page, laterTitle)).toContainText(later)
  await expect(entry(tree(page), title)).toHaveCount(0)
  const catalog = await read(page, '/api/v1/workshops/' + created.entry.workshop + '/tree', 'tree')
  expect(catalog.entries.filter(e => e.parent === book.key && (e.title === title || e.title === laterTitle)))
    .toEqual([{ ...created.entry, title: laterTitle }])
})

test('文書タブで情報を編集し、本文の選択範囲とスクロール位置を保つ', async ({ page, library: _library }) => {
  await page.setViewportSize({ width: 390, height: 460 })
  await edit(page, '基本')
  const editor = form(page)
  const title = editorTitle(page)
  const operations = editor.getByRole('toolbar', { name: '操作' })
  const undo = button(operations, '取り消し')
  const redo = button(operations, 'やり直し')
  const stage = editor.locator('.richtext-stage')
  const paragraph = bodyEditor(page).locator('p:has(+ .reader-table)').first()
  const text = '文書タブを開く前の本文'
  await expect(title).toHaveText(book.title)
  await expect(titleField(page)).toHaveCount(0)
  await expect(editor.getByRole('region', { name: 'タグ', exact: true })).toHaveCount(0)
  await expect(editor.locator('.editor-information')).toHaveCount(0)
  await replaceText(paragraph, text)
  await selectContents(paragraph)
  await expect(undo).toBeEnabled()
  const scrollTop = () => stage.evaluate(node => node.scrollTop)
  const before = await scrollTop()
  expect(before).toBeGreaterThan(0)

  await documentTab(page).click()
  const settings = editor.getByRole('tabpanel', { name: '文書', exact: true })
  await expect(settings).toBeVisible()
  await expect(bodyEditor(page)).toBeHidden()
  await expect(undo).toBeDisabled()
  await expect(redo).toBeDisabled()
  await expect(titleField(page)).toHaveValue(book.title)
  await expect(settings.getByRole('region', { name: 'タグ', exact: true })).toBeVisible()
  await expect(settings.locator('.editor-information output')).toHaveText([book.id, owner + '/sousarc/' + book.id])
  const operationHeader = editor.locator('.editor-operation-header')
  const height = (await operationHeader.boundingBox())!.height
  const renamed = '長いタイトルで折り返しと横幅を確認する'.repeat(5)
  await titleField(page).fill(renamed)
  await expect(title).toHaveText(renamed)
  const headerBox = (await operationHeader.boundingBox())!
  const operationsBox = (await operationHeader.locator('.richtext-operations').boundingBox())!
  const titleBox = (await title.boundingBox())!
  const availableCenter = (operationsBox.x + operationsBox.width + headerBox.x + headerBox.width) / 2
  expect(Math.abs(headerBox.height - height)).toBeLessThanOrEqual(1)
  expect(Math.abs(titleBox.x + titleBox.width / 2 - availableCenter)).toBeLessThanOrEqual(1)
  await expect(title).toHaveCSS('text-align', 'center')
  const summary = settings.getByRole('textbox', { name: /一言要約/ })
  const overview = settings.getByRole('textbox', { name: /概要/ })
  await summary.fill('文書タブで書いた要約')
  await overview.fill('# 文書タブで書いた概要')
  expect(await settings.evaluate(node => node.scrollTop)).toBeGreaterThan(0)
  await expect(overview).toBeInViewport()
  await expect(title).toBeInViewport()
  await expect(button(editor, '保存')).toBeInViewport()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)

  await ribbonTab(editor, '基本').click()
  await expect(settings).toBeHidden()
  await expect(title).toHaveText(renamed)
  await expect.poll(async () => Math.abs((await scrollTop()) - before)).toBeLessThanOrEqual(1)
  await button(editor.getByRole('toolbar', { name: '本文の書式' }), '太字').click()
  await expect(paragraph.locator('strong')).toHaveText(text)
  await undo.click()
  await expect(paragraph.locator('strong')).toHaveCount(0)
  await redo.click()
  await expect(paragraph.locator('strong')).toHaveText(text)

  await documentTab(page).click()
  await expect(summary).toHaveValue('文書タブで書いた要約')
  await expect(overview).toHaveValue('# 文書タブで書いた概要')
})

test('基本リボンの見本とグループを表示し、マウスとキーボードで操作の説明を開く', async ({ page, library: _library }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  await edit(page, '基本')
  const editor = form(page)
  const body = bodyEditor(page)
  const toolbar = editor.getByRole('toolbar', { name: '本文の書式' })
  await expect(toolbar.getByRole('group')).toHaveCount(7)
  for (const name of ['段落', '強調', '打消', 'リスト', '引用・リンク', 'コード', '文字装飾']) {
    await expect(toolbar.getByRole('group', { name, exact: true })).toBeVisible()
  }
  const emphasis = toolbar.getByRole('group', { name: '強調', exact: true })
  const italic = button(emphasis, '斜体')
  const bold = button(emphasis, '太字')
  const dots = button(emphasis, '傍点')
  await expect(bold).toHaveText('A')
  await expect(bold).toHaveAttribute('aria-pressed', 'false')
  const italicBox = (await italic.boundingBox())!
  const boldBox = (await bold.boundingBox())!
  const dotsBox = (await dots.boundingBox())!
  expect(Math.abs(italicBox.x - boldBox.x)).toBeLessThanOrEqual(1)
  expect(Math.abs(boldBox.x - dotsBox.x)).toBeLessThanOrEqual(1)
  expect(italicBox.y + italicBox.height).toBeLessThanOrEqual(boldBox.y)
  expect(boldBox.y + boldBox.height).toBeLessThanOrEqual(dotsBox.y)

  await body.getByRole('heading', { level: 1 }).click()
  await expect(bold).toBeDisabled()
  const now = new Date()
  await page.clock.install({ time: now })
  await page.clock.pauseAt(new Date(now.getTime() + 1000))
  const tooltip = page.getByRole('tooltip')
  const hoverForHint = async () => {
    await bold.evaluate(node => node.scrollIntoView({ block: 'nearest', inline: 'start' }))
    const box = (await bold.boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.clock.runFor(999)
    await expect(tooltip).toBeHidden()
    await page.clock.runFor(51)
    await expect(tooltip).toBeVisible()
    await expect(tooltip).toHaveText('太字を適用')
    await expect(bold).toHaveAccessibleDescription('太字を適用')
    const { x, y, width, height } = (await tooltip.boundingBox())!
    const viewport = page.viewportSize()!
    const bar = (await editor.locator('.richtext-tools').boundingBox())!
    expect(y >= bar.y + bar.height - 1 || y + height <= bar.y + 1).toBe(true)
    expect(x).toBeGreaterThanOrEqual(0)
    expect(y).toBeGreaterThanOrEqual(0)
    expect(x + width).toBeLessThanOrEqual(viewport.width)
    expect(y + height).toBeLessThanOrEqual(viewport.height)
    await page.keyboard.press('Escape')
    await expect(tooltip).toBeHidden()
    await page.mouse.move(0, 0)
  }
  await hoverForHint()

  await page.setViewportSize({ width: 210, height: 640 })
  const paragraph = body.locator('p').filter({ hasText: 'この文書と配下のページは' })
  await paragraph.click()
  await expect(bold).toBeEnabled()
  await hoverForHint()
  await italic.press('ArrowRight')
  await expect(bold).toBeFocused()
  await expect(tooltip).toBeVisible()
  await expect(tooltip).toHaveText('太字を適用')
  await page.keyboard.press('Escape')
  await expect(tooltip).toBeHidden()
  await expect(bold).toBeFocused()
  await bold.press('ArrowDown')
  await expect(dots).toBeFocused()
  await dots.press('ArrowUp')
  await expect(bold).toBeFocused()
  await page.clock.resume()

  await selectContents(paragraph)
  const selectedText = await paragraph.innerText()
  await expect(bold).toHaveAttribute('aria-pressed', 'false')
  await bold.click()
  await expect(body).toBeFocused()
  await expect(bold).toHaveAttribute('aria-pressed', 'true')
  await expect(paragraph.locator('strong')).toHaveText(selectedText)
})

test('1024×640 と狭幅で日本語 IME・書式・表・リンクを編集し、保存した本文を閲覧する', async ({ page, library }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  const title = 'フィールド手帳'
  const created = await create(page, title)
  const editor = form(page)
  const body = bodyEditor(page)
  const toolbar = editor.getByRole('toolbar', { name: '本文の書式' })
  const operations = editor.getByRole('toolbar', { name: '操作' })
  const undo = button(operations, '取り消し')
  const redo = button(operations, 'やり直し')
  await expect(undo).toBeDisabled()
  await expect(redo).toBeDisabled()
  await expect(undo).toHaveText('←')
  await expect(redo).toHaveText('→')
  await expect(button(toolbar, '取り消し')).toHaveCount(0)
  await expect(editorTitle(page)).toBeInViewport()
  await expect(toolbar).toBeInViewport()
  await expect(button(editor, '保存')).toBeInViewport()
  const first = body.locator('p').first()
  await first.click()
  const cdp = await page.context().newCDPSession(page)
  try {
    for (const text of ['せいたい', '生態観察']) {
      await cdp.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length })
      await expect(first).toHaveText(text)
    }
    await cdp.send('Input.insertText', { text: '生態観察' })
  } finally {
    await cdp.detach()
  }
  await expect(first).toHaveText('生態観察')
  await ribbonTab(editor, '挿入').click()
  await undo.click()
  await expect(first).toBeEmpty()
  await expect(ribbonTab(editor, '挿入')).toHaveAttribute('aria-selected', 'true')
  await expect(undo).toBeDisabled()
  await ribbonTab(editor, '関数').click()
  await redo.click()
  await expect(first).toHaveText('生態観察')
  await expect(ribbonTab(editor, '関数')).toHaveAttribute('aria-selected', 'true')
  await expect(redo).toBeDisabled()
  await ribbonTab(editor, '基本').click()
  await selectContents(first)
  await button(toolbar, '太字').click()
  await expect(first.locator('strong')).toHaveText('生態観察')
  await button(toolbar, '傍点').click()
  await expect(first.locator('em')).toHaveText('生態観察')
  await ribbonTab(editor, '関数').click()
  await expect(editor.getByText('表のデータセルを1つ選択してください。', { exact: true })).toBeVisible()
  await ribbonTab(editor, '基本').click()
  await button(toolbar, '斜体').click()
  await button(toolbar, '小字').click()
  await button(toolbar, '打ち消し線').click()
  for (const tag of ['i', 'small', 's']) await expect(first.locator(tag)).toHaveText('生態観察')

  const external = 'https://example.test/field-notes'
  const internal = 'sarcdoc:' + money.key + '#' + money.anchor
  for (const [kind, label, href] of [['外部リンク', '観察資料', external], ['内部リンク', '交換札の節へ', internal]]) {
    await button(toolbar, '段落').click()
    await page.keyboard.insertText(label)
    const paragraph = body.locator('p').filter({ hasText: label })
    await selectContents(paragraph)
    await button(toolbar, kind).click()
    const dialog = page.getByRole('dialog', { name: 'リンクの編集', exact: true })
    const target = dialog.getByLabel(kind + '先')
    if (kind === '外部リンク') {
      await target.fill('未設定')
      await target.press('Enter')
      await expect(dialog.getByRole('alert')).toBeVisible()
      await target.press('Escape')
      await expect(dialog).toBeHidden()
      await expect(body).toBeFocused()
      await button(toolbar, kind).click()
    } else {
      await dialog.getByText('リンク先を直接入力', { exact: true }).click()
    }
    await target.fill(href)
    await button(dialog, 'リンクを適用').click()
    await expect(paragraph.getByRole('link')).toHaveAttribute('href', href)
  }
  await expect(ribbonTab(editor, 'テーブル編集')).toBeDisabled()
  await ribbonTab(editor, '挿入').click()
  await button(toolbar, '表を挿入').click()
  await expect(ribbonTab(editor, '挿入')).toHaveAttribute('aria-selected', 'true')
  const table = body.getByRole('table')
  const rows = table.getByRole('row')
  await rows.first().getByRole('columnheader').first().click()
  await ribbonTab(editor, 'テーブル編集').click()
  const controls = toolbar
  await expect(controls.getByRole('group')).toHaveCount(5)
  for (const name of ['行', '列', 'ヘッダ', 'セル', '表題']) {
    await expect(controls.getByRole('group', { name, exact: true })).toBeVisible()
  }
  const rowGroup = controls.getByRole('group', { name: '行', exact: true })
  const columnGroup = controls.getByRole('group', { name: '列', exact: true })
  const addRowBox = (await button(rowGroup, '行を追加').boundingBox())!
  const removeRowBox = (await button(rowGroup, '行を削除').boundingBox())!
  const addColumnBox = (await button(columnGroup, '列を追加').boundingBox())!
  const removeColumnBox = (await button(columnGroup, '列を削除').boundingBox())!
  expect(Math.abs(addRowBox.x - removeRowBox.x)).toBeLessThanOrEqual(1)
  expect(Math.abs(addColumnBox.x - removeColumnBox.x)).toBeLessThanOrEqual(1)
  expect(Math.abs(addRowBox.y - addColumnBox.y)).toBeLessThanOrEqual(1)
  expect(Math.abs(removeRowBox.y - removeColumnBox.y)).toBeLessThanOrEqual(1)
  expect(addRowBox.x + addRowBox.width).toBeLessThanOrEqual(addColumnBox.x)
  expect(addRowBox.y + addRowBox.height).toBeLessThanOrEqual(removeRowBox.y)
  await expect(button(controls, '表題を削除')).toBeDisabled()
  await expect(controls.getByLabel('ヘッダの位置')).toHaveValue('first_row')
  const initialRows = await rows.count()
  const initialColumns = await rows.first().getByRole('columnheader').count()
  await button(controls, '行を追加').click()
  await expect(rows).toHaveCount(initialRows + 1)
  await button(controls, '列を追加').click()
  await expect(rows.first().getByRole('columnheader')).toHaveCount(initialColumns + 1)
  await replaceText(rows.first().locator('th').first(), '季節')
  await button(controls, '表題を編集').click()
  await replaceText(table.locator('caption'), '観察表')

  await page.setViewportSize({ width: 390, height: 640 })
  await expect(button(editor, '保存')).toBeInViewport()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  const cell = rows.last().getByRole('cell').last()
  await replaceText(cell, '秋')
  const receipt = await save(page, editPath(created.entry.key))
  expect(receipt.revision).toBe('2')
  await view(page, title)
  const reader = article(page, title)
  await expect(reader.locator('strong')).toHaveText('生態観察')
  await expect(reader.locator('em')).toHaveText('生態観察')
  for (const tag of ['i', 'small', 's']) await expect(reader.locator(tag)).toHaveText('生態観察')
  const savedTable = reader.getByRole('table', { name: '観察表' })
  await expect(savedTable.getByRole('row')).toHaveCount(initialRows + 1)
  await expect(savedTable.getByRole('columnheader')).toHaveCount(initialColumns + 1)
  await expect(savedTable.getByRole('columnheader', { name: '季節' })).toBeVisible()
  await expect(savedTable.getByRole('cell', { name: '秋' })).toBeVisible()
  await expect(reader.getByRole('link', { name: '観察資料' })).toHaveAttribute('href', external)
  expect((await snapshot(page, receipt.entry.key)).body?.schema_version).toBe(10)
  await edit(page, '基本')
  await expect(bodyEditor(page).locator('p small').first()).toHaveText('生態観察')
  await view(page, title)
  const [destination] = await Promise.all([
    page.waitForResponse(r => {
      const url = new URL(r.url())
      return url.pathname === '/api/v1/document-header' && url.searchParams.get('key') === money.key
    }),
    reader.getByRole('link', { name: '交換札の節へ' }).click(),
  ])
  expect(destination.ok()).toBe(true)
  await expect(article(page, money.title).locator('[data-anchor="' + money.anchor + '"] > h2')).toBeInViewport()
  expect(new URL(page.url()).origin).toBe(library.url)
})

const legacyReceipts = [1, 9].flatMap(version => [true, false].map(processed => ({ version, processed })))
for (const { version, processed } of legacyReceipts) {
  test(`旧形式の表を含む端末下書きを復元し、旧保存要求の受領記録を照合する (v${version}、${processed ? '受領済み' : '未受領'})`, async ({ page, library: _library }) => {
    const title = '移行前の表'
    const editedTitle = '送信後に書いたタイトル'
    const created = await create(page, title)
    const original = await snapshot(page, created.entry.key)
    await documentTab(page).click()
    await titleField(page).fill(editedTitle)
    await stored(page)

    let next = 0
    const key = () => {
      const bytes = Buffer.alloc(8)
      bytes.writeUInt32BE(++next, 4)
      return bytes.toString('base64url')
    }
    const legacyCell = (label: string, header: boolean) => ({ type: 'table_cell' as const, key: key(), header,
      children: [{ type: 'text' as const, key: key(), text: label }] })
    const legacyTable = {
      type: 'table', anchor: key(), children: [
        { type: 'table_row', key: key(), children: [legacyCell('品名', true)] },
        { type: 'table_row', key: key(), children: [legacyCell('春', false), legacyCell('夏', true)] },
      ],
    }
    const root = original.body!['doc-root']
    const migratedRows = legacyTable.children.map((row, index) => ({
      type: 'table_row' as const, key: row.key,
      cols: [
        ...row.children.map(cell => ({
          type: 'table_cell' as const, key: cell.key,
          children: cell.children,
        })),
        ...(index === 0 ? [{ type: 'table_cell' as const, key: key(),
          children: [] }] : []),
      ],
    }))
    const header = { metadata: { key: legacyTable.anchor }, settings: { header_position: 'first_row' as const } }
    const migrated: EditableBody = { schema_version: 10, 'doc-root': {
      ...root, children: [{ type: 'table', header, body: { rows: migratedRows } }],
    } }
    const previewTable = { type: 'table', header, body: { rows: migratedRows.map(row => ({
      ...row, cols: row.cols.map(cell => ({
        ...cell, children: [{ type: 'paragraph', key: key(), children: cell.children }],
      })),
    })) } }
    // In the preview the base is already v9. Only the cell shape identifies the legacy draft.
    const legacy = { schema_version: version, 'doc-root': { ...root, children: [version === 1 ? legacyTable : previewTable] } }
    const command = { mode: 'update', key: created.entry.key,
      payload: { base_revision: original.revision, request_id: randomUUID(), body: legacy } }
    const path = editPath(created.entry.key)
    const receiptPath = '/api/v1/documents/' + created.entry.key + '/edit-receipt'
    const receiptQuery = receiptPath + '?mode=update&request_id=' + command.payload.request_id
    // Reproduce an existing receipt using a valid v10 request. The legacy command lives only in IndexedDB.
    if (processed) expect(await postDocument(page, path, 'update', { ...command.payload, body: migrated })).toBe(200)
    await page.evaluate(({ command, title }) => new Promise<void>((resolve, reject) => {
      const open = indexedDB.open('sousarc.editor.drafts')
      open.onerror = () => reject(open.error)
      open.onsuccess = () => {
        const db = open.result
        const tx = db.transaction('drafts', 'readwrite')
        const scan = tx.objectStore('drafts').openCursor()
        let found = false
        scan.onsuccess = () => {
          const cursor = scan.result
          if (!cursor) return
          const row = cursor.value
          if (row.value.draft?.entry.key === command.key) {
            found = true
            const draft = { ...row.value.draft, body: command.payload.body }
            const base = { ...row.value.base, body: { ...row.value.base.body, schema_version: command.payload.body.schema_version } }
            row.value = { ...row.value, base, draft, pending: { command, submitted: { ...draft, title } } }
            cursor.update(row)
          }
          cursor.continue()
        }
        tx.oncomplete = () => { db.close(); if (found) resolve(); else reject(Error('missing local draft')) }
        tx.onabort = () => { db.close(); reject(tx.error) }
      }
    }), { command, title })

    const posts: string[] = []
    page.on('request', request => {
      if (new URL(request.url()).pathname === path && request.method() === 'POST') posts.push(request.url())
    })
    const lookup = page.waitForResponse(response => {
      const url = new URL(response.url())
      return url.pathname === receiptPath && url.searchParams.get('mode') === 'update' &&
        url.searchParams.get('request_id') === command.payload.request_id && response.request().method() === 'GET'
    })
    await page.reload()
    await expect(editorTitle(page)).toHaveText(editedTitle)
    await ribbonTab(form(page), '基本').click()
    const table = bodyEditor(page).getByRole('table')
    await expect(table.locator('th')).toHaveText(['品名', ''])
    await expect(table.locator('td')).toHaveText(['春', '夏'])
    await expect(table.locator('th > p, td > p')).toHaveCount(0)
    expect((await lookup).status()).toBe(processed ? 200 : 204)
    await expect(button(form(page), '保存')).toBeEnabled()
    await expect(form(page).locator('footer')).toContainText('サーバーに未保存')
    expect(posts).toHaveLength(0)
    expect((await snapshot(page, created.entry.key)).revision).toBe(processed ? '2' : '1')

    const receipt = await save(page, path)
    expect(receipt.revision).toBe(processed ? '3' : '2')
    expect(posts).toHaveLength(1)
    // The old request ID remains unclaimed if the previous save never reached the server.
    expect(await page.evaluate(async url => (await fetch(url)).status, receiptQuery)).toBe(processed ? 200 : 204)
    const saved = await snapshot(page, created.entry.key)
    expect(saved.body?.schema_version).toBe(10)
    expect(saved.body!['doc-root'].anchor).toBe(original.body!['doc-root'].anchor)
    expectNodeKeys(saved.body!['doc-root'], new Set())
    const savedTable = saved.body!['doc-root'].children[0]
    expect(savedTable).toMatchObject({
      type: 'table', header: { metadata: { key: legacyTable.anchor }, settings: { header_position: 'first_row' } },
    })
    if (savedTable.type !== 'table') throw new Error('復元した表がありません')
    if (version === 9) expect(savedTable.body.rows).toEqual(migratedRows)
    expect(savedTable.body.rows.map(row => row.key)).toEqual(legacyTable.children.map(row => row.key))
    for (const [rowIndex, row] of legacyTable.children.entries()) {
      for (const [colIndex, cell] of row.children.entries()) {
        expect(savedTable.body.rows[rowIndex].cols[colIndex]).toMatchObject({
          type: 'table_cell', key: cell.key, children: cell.children,
        })
      }
    }
    await view(page, editedTitle)
    const restored = article(page, editedTitle).getByRole('table')
    await expect(restored.locator('th')).toHaveText(['品名', ''])
    await expect(restored.locator('th > p, td > p')).toHaveCount(0)
  })
}

test('表のヘッダ方向とセル結合を保存し、警告・解除・取り消しを扱う', async ({ page, library: _library }) => {
  const title = '名前と種類の記録'
  const created = await create(page, title)
  const editor = form(page)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await ribbonTab(editor, '挿入').click()
  await button(editor, '表を挿入').click()
  const table = body.getByRole('table')
  const heads = table.locator('th')
  const values = table.locator('td')
  await replaceText(heads.nth(0), '名前')
  await replaceText(heads.nth(1), '種類')
  await replaceText(values.nth(0), '春')
  await replaceText(values.nth(1), '夏')
  await ribbonTab(editor, 'テーブル編集').click()
  const position = editor.getByLabel('ヘッダの位置')
  const merge = button(editor, 'セルを結合')
  const split = button(editor, '結合を解除')
  async function range(cells: Locator) {
    await cells.nth(0).click()
    await cells.nth(1).click({ modifiers: ['Shift'] })
  }

  await range(values)
  await merge.click()
  await button(editor, 'キャンセル').click()
  await expect(values).toHaveText(['春', '夏'])
  await range(values)
  await merge.click()
  await button(editor, '結合する').click()
  await expect(values).toHaveText(['春'])
  await expect(values).toHaveAttribute('colspan', '2')
  await position.selectOption('first_column')
  await expect(table.locator('th[scope=row]')).toHaveText(['名前', '春'])
  await expect(table.locator('td')).toHaveText(['種類', ''])
  await values.first().click()
  await heads.last().hover()
  await expect(heads.last()).toHaveCSS('background-color', 'rgb(214, 232, 249)')
  await expect(heads.first()).toHaveCSS('background-color', 'rgb(251, 247, 216)')
  await expect(values.last()).toHaveCSS('background-color', 'rgb(252, 241, 241)')
  await button(editor, '取り消し').click()
  await expect(position).toHaveValue('first_row')
  await expect(values).toHaveAttribute('colspan', '2')

  await range(heads)
  await merge.click()
  await button(editor, '結合する').click()
  await position.selectOption('first_column')
  await expect(position).toHaveValue('first_row')
  await expect(editor.getByRole('alert')).toContainText('解除')
  await expect(heads).toHaveClass(/table-cell-warning/)
  await heads.hover()
  await expect(heads).toHaveCSS('outline-style', 'dashed')
  await values.click()
  await expect(heads).toHaveClass(/table-cell-warning/)
  await heads.click()
  await split.click()
  await expect(editor.getByRole('alert')).toHaveCount(0)
  await expect(heads).toHaveText(['名前', ''])
  await replaceText(heads.nth(1), '種類')

  await save(page, editPath(created.entry.key))
  await view(page, title)
  const saved = article(page, title).getByRole('table')
  await expect(saved.getByRole('columnheader')).toHaveText(['名前', '種類'])
  const firstHeader = await saved.getByRole('columnheader', { name: '名前' }).getAttribute('id')
  await expect(saved.getByRole('cell', { name: '春' })).toHaveAttribute('headers', firstHeader!)
  await expect(saved.getByRole('cell', { name: '春' })).toHaveAttribute('colspan', '2')
  await edit(page, '基本')
  await expect(body.locator('td')).toHaveAttribute('colspan', '2')
  await body.locator('td').click()
  await ribbonTab(editor, 'テーブル編集').click()
  await position.selectOption('none')
  await expect(table.locator('th')).toHaveCount(0)
  await values.first().hover()
  await expect(values.first()).toHaveCSS('background-color', 'rgb(239, 246, 253)')
  await expect(values.nth(1)).toHaveCSS('background-color', 'rgb(253, 245, 245)')
})

test('HTML表の貼り付けとキーボードの範囲選択で縦結合し、先頭の削除後も代表の値を保つ', async ({ page, library: _library }) => {
  const title = '縦方向の表'
  const created = await create(page, title)
  const editor = form(page)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await body.evaluate(element => {
    const clipboard = new DataTransfer()
    clipboard.setData('text/html', '<table><tbody><tr><th>春</th><td>代表の値</td></tr><tr><th>夏</th><td></td></tr><tr><th>秋</th><td></td></tr></tbody></table>')
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: clipboard, bubbles: true, cancelable: true }))
  })
  const table = body.getByRole('table')
  await expect(table.getByRole('rowheader')).toHaveText(['春', '夏', '秋'])
  await table.locator('td').first().click()
  await ribbonTab(editor, 'テーブル編集').click()
  await expect(editor.getByLabel('ヘッダの位置')).toHaveValue('first_column')
  await table.locator('td').first().click()
  await page.keyboard.press('Shift+ArrowDown')
  await button(editor, 'セルを結合').click()
  await expect(table.locator('td[rowspan="2"]')).toHaveText('代表の値')
  await table.locator('th').first().click()
  await button(editor, '行を削除').click()
  await expect(table.locator('th')).toHaveText(['夏', '秋'])
  await expect(table.locator('td')).toHaveText(['代表の値', ''])
  await save(page, editPath(created.entry.key))
  await view(page, title)
  await expect(article(page, title).getByRole('rowheader')).toHaveText(['夏', '秋'])
  await expect(article(page, title).getByRole('cell')).toHaveText(['代表の値', ''])
})

test('表の範囲を選び直し、選択したセルの文字だけにリンクを付けて保存する', async ({ page, library: _library }) => {
  const title = '項目別の参考資料'
  const created = await create(page, title)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await body.evaluate(element => {
    const clipboard = new DataTransfer()
    clipboard.setData('text/html', '<table><tr><td>A2</td><td><strong>B2</strong></td><td></td><td>D2</td></tr>' +
      '<tr><td>A3</td><td>B3</td><td>C3</td><td>D3</td></tr></table>')
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: clipboard, bubbles: true, cancelable: true }))
  })
  const cells = body.locator('td')
  const selected = body.locator('.table-cell-selected')
  const content = ['A2', 'B2', '', 'D2', 'A3', 'B3', 'C3', 'D3']
  await expect(cells).toHaveText(content)
  await body.locator('table').evaluate(el => el.scrollIntoView({ block: 'center' }))
  async function drag(from: number, to: number) {
    const start = (await cells.nth(from).locator('[data-ssdf-text]').boundingBox())!
    const end = (await cells.nth(to).boundingBox())!
    await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2)
    await page.mouse.down()
    await page.mouse.move(end.x + end.width / 2, end.y + end.height / 2)
    await page.mouse.up()
  }
  await drag(1, 6)
  await expect(selected).toHaveText(['B2', '', 'B3', 'C3'])
  await drag(3, 7)
  await expect(selected).toHaveText(['D2', 'D3'])
  await drag(6, 1)
  await expect(selected).toHaveText(['B2', '', 'B3', 'C3'])
  const dialog = page.getByRole('dialog', { name: 'リンクの編集' })
  await button(form(page), '内部リンク').click()
  await dialog.getByRole('button', { name: money.title }).click()
  await dialog.getByRole('treeitem', { name: '交換札の仕組み' }).click()
  await expect(cells.locator(`a[href="sarcdoc:${money.key}#${money.anchor}"]`)).toHaveText(['B2', 'B3', 'C3'])
  await expect(cells.locator('strong')).toHaveText('B2')
  await page.keyboard.press('Control+z')
  await expect(cells.locator('a')).toHaveCount(0)
  await expect(selected).toHaveText(['B2', '', 'B3', 'C3'])
  await button(form(page), '外部リンク').click()
  const href = 'https://example.org/ref'
  await dialog.getByLabel('外部リンク先').fill(href)
  await button(dialog, 'リンクを適用').click()
  await expect(cells.locator('a')).toHaveText(['B2', 'B3', 'C3'])
  await save(page, editPath(created.entry.key))
  await view(page, title)
  await page.reload()
  const saved = article(page, title).locator('table')
  await expect(saved.locator('td')).toHaveText(content)
  await expect(saved.locator('td a')).toHaveText(['B2', 'B3', 'C3'])
  await expect(saved.locator('strong')).toHaveText('B2')
  const table = (await snapshot(page, created.entry.key)).body!['doc-root'].children.find(b => b.type === 'table')!
  expectNodeKeys(table, new Set())
  await edit(page, '基本')
  await expect(cells.locator(`a[href="${href}"]`)).toHaveText(['B2', 'B3', 'C3'])
})

// Place the last line of prose and the first table cell in the same viewport before measuring.
async function checkRibbonLayout(editor: Locator) {
  const page = editor.page()
  const stage = editor.locator('.richtext-stage')
  const tools = editor.locator('.richtext-tools')
  const prose = stage.locator('p:has(+ .reader-table)').first()
  const cell = stage.getByRole('table').first().locator('th, td').first()
  await ribbonTab(editor, '基本').click()
  await prose.evaluate(paragraph => {
    const stage = paragraph.closest('.richtext-stage')!
    const bottom = paragraph.getBoundingClientRect().bottom
    stage.scrollTop += bottom - stage.getBoundingClientRect().top - stage.clientHeight / 4
  })
  const box = (await prose.boundingBox())!
  const clickProse = () => page.mouse.click(box.x + 8, box.y + box.height - 6)
  await clickProse()
  const tableTab = ribbonTab(editor, 'テーブル編集')
  await expect(tableTab).toBeDisabled()
  const measure = () => tools.evaluate(bar => {
    const stage = bar.parentElement!.querySelector('.richtext-stage')!
    return [bar.getBoundingClientRect().height, stage.getBoundingClientRect().top, stage.scrollTop]
  })
  const before = await measure()
  expect(before[2]).toBeGreaterThan(0)
  const stable = async () => {
    const after = await measure()
    for (const [i, value] of after.entries()) expect(Math.abs(value - before[i])).toBeLessThanOrEqual(1)
  }
  const enabled = editor.getByRole('tablist').getByRole('tab', { disabled: false })
  await ribbonTab(editor, '基本').press('End')
  await expect(enabled.last()).toBeFocused()
  await enabled.last().press('Home')
  await expect(enabled.first()).toBeFocused()
  await enabled.first().press('ArrowRight')
  await expect(enabled.nth(1)).toBeFocused()
  await ribbonTab(editor, '挿入').click()
  await expect(ribbonTab(editor, '挿入')).toHaveAttribute('aria-selected', 'true')
  await stable()
  const cellBox = (await cell.boundingBox())!
  const stageBox = (await stage.boundingBox())!
  expect(cellBox.y + 7).toBeLessThan(stageBox.y + stageBox.height)
  await page.mouse.click(cellBox.x + 12, cellBox.y + 7)
  await expect(tableTab).toBeEnabled()
  await expect(ribbonTab(editor, '挿入')).toHaveAttribute('aria-selected', 'true')
  await stable()
  await tableTab.click()
  await stable()
  const toolbar = editor.getByRole('toolbar', { name: '本文の書式' })
  const last = button(toolbar, '表題を削除')
  await last.scrollIntoViewIfNeeded()
  await expect(last).toBeInViewport()
  await stable()
  await clickProse()
  await expect(tableTab).toBeDisabled()
  await expect(ribbonTab(editor, '挿入')).toHaveAttribute('aria-selected', 'true')
  await stable()
  const overflows = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)
  expect(overflows).toBe(false)
}

test('表の選択とタブの横スクロールで本文の位置を保つ', async ({ page, library: _library }) => {
  await edit(page, '基本')
  for (const width of [1024, 390]) {
    await page.setViewportSize({ width, height: 640 })
    await checkRibbonLayout(form(page))
  }
  await page.setViewportSize({ width: 210, height: 850 })
  const editor = form(page)
  const basic = ribbonTab(editor, '基本')
  await basic.click()
  await bodyEditor(page).locator('p').first().click()
  const toolbar = editor.getByRole('toolbar', { name: '本文の書式' })
  const commandStrip = editor.getByRole('tabpanel', { name: '基本', exact: true }).locator('..')
  expect(await commandStrip.evaluate(strip => strip.scrollWidth - strip.clientWidth)).toBeGreaterThan(0)
  const first = toolbar.getByRole('combobox', { name: '見出し', exact: true })
  const last = button(toolbar, '背景色')
  await first.press('End')
  await expect(last).toBeFocused()
  await expect(last).toBeInViewport()
  expect(await commandStrip.evaluate(strip => strip.scrollLeft)).toBeGreaterThan(0)
  await last.press('ArrowLeft')
  const foreground = button(toolbar, '文字色')
  await expect(foreground).toBeFocused()
  // The caret has no ruby, so left skips the disabled reading command.
  await foreground.press('ArrowLeft')
  const inlineCode = button(toolbar, '行内コード')
  await expect(inlineCode).toBeFocused()
  await inlineCode.press('ArrowLeft')
  const internalLink = button(toolbar, '内部リンク')
  await expect(internalLink).toBeFocused()
  await internalLink.press('Home')
  await expect(first).toBeFocused()
  await expect(first).toBeInViewport()
  await bodyEditor(page).locator('table :is(td,th)').first().click()
  await ribbonTab(editor, 'テーブル編集').click()
  const tabStrip = editor.locator('.richtext-strip:has(.richtext-tabs)')
  expect(await tabStrip.evaluate(strip => strip.scrollLeft)).toBeGreaterThan(0)
  await bodyEditor(page).locator('p').first().click()
  await expect(basic).toHaveAttribute('aria-selected', 'true')
  await expect(bodyEditor(page)).toBeFocused()
  const visible = (await tabStrip.boundingBox())!
  const buttonBox = (await basic.boundingBox())!
  expect(buttonBox.x).toBeGreaterThanOrEqual(visible.x - 1)
  expect(buttonBox.x + buttonBox.width).toBeLessThanOrEqual(visible.x + visible.width + 1)
  await view(page, book.title)
  const { bookPane: right } = await splitLifeAndBook(page)
  await edit(right, '基本')
  await checkRibbonLayout(form(right))
})

test('上下分割でペインの高さが小さくても本文を編集できる', async ({ page, library: _library }) => {
  const { bookPane } = await splitLifeAndBook(page, 'bottom')
  await edit(bookPane, '基本')
  await page.setViewportSize({ width: 1100, height: 535 })
  const editor = form(bookPane)
  const scroll = editor.locator('.richtext-editor')
  const stage = editor.locator('.richtext-stage')
  await expect.poll(() => stage.evaluate(el => el.clientHeight)).toBeGreaterThan(50)
  await expect.poll(() => scroll.evaluate(el => el.scrollHeight - el.clientHeight)).toBeGreaterThan(0)
  const paragraph = bodyEditor(bookPane).locator('p').first()
  await paragraph.click()
  await page.keyboard.insertText('上下分割テスト')
  await expect(paragraph).toContainText('上下分割テスト')
  await expect(button(editor, '保存')).toBeInViewport()
  const undo = button(editor.getByRole('toolbar', { name: '操作' }), '取り消し')
  await undo.focus()
  await expect(page.getByRole('tooltip')).toBeVisible()
  await scroll.evaluate(el => { el.scrollTop = el.scrollHeight })
  await expect(page.getByRole('tooltip')).toBeHidden()
})

async function markdownHasColor(code: Locator) {
  return code.evaluate(root => {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    let heading: string | undefined
    let plain: string | undefined
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const color = getComputedStyle(node.parentElement!).color
      if (node.textContent?.includes('星図')) heading = color
      if (node.textContent?.includes('素の行')) plain = color
    }
    return !!heading && !!plain && heading !== plain
  })
}

test('本文のTabは下書き破棄へ移動せず、コードの字下げは下書きと保存後の本文に残る', async ({ page, library: _library }) => {
  const title = 'Tabの編集操作'
  const created = await create(page, title)
  const body = bodyEditor(page)
  const discard = button(form(page), '下書きを破棄')
  await replaceText(body.locator('p').first(), '前後')
  await expect(discard).toBeEnabled()
  await page.keyboard.press('ArrowLeft')
  for (const key of ['Tab', 'Tab', 'Shift+Tab']) {
    await page.keyboard.press(key)
    await expect(body).toBeFocused()
  }
  await page.keyboard.insertText('と')
  await expect(body.locator('p').first()).toHaveText('前と後')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Tab')
  await expect(discard).toBeFocused()

  await body.locator('p').first().click()
  await ribbonTab(form(page), '挿入').click()
  await button(form(page).getByRole('toolbar', { name: '本文の書式' }), 'コードブロック').click()
  const code = body.getByRole('textbox', { name: 'コードブロックの本文' })
  await code.click()
  await page.keyboard.insertText('alpha')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('Tab')
  await expect(code).toBeFocused()
  const expected = '    alpha'
  await expect.poll(() => code.textContent()).toBe(expected)
  await expect(code).toHaveCSS('tab-size', '4')
  await stored(page)
  await page.reload()
  await expect.poll(() => code.textContent()).toBe(expected)
  await save(page, editPath(created.entry.key))
  await view(page, title)
  await page.reload()
  const rendered = article(page, title).locator('pre > code')
  await expect.poll(() => rendered.textContent()).toBe(expected)
  await expect(rendered).toHaveCSS('tab-size', '4')
  expect((await snapshot(page, created.entry.key)).body!['doc-root'].children).toContainEqual(
    expect.objectContaining({ type: 'code_block', text: expected }))
})

test('Markdown の色と空白を閲覧まで保持し、コード境界を越えて同じ履歴を操作する', async ({ page, library }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  const title = 'Markdown 観察記録'
  const created = await create(page, title)
  const body = bodyEditor(page)
  const toolbar = form(page).getByRole('toolbar', { name: '本文の書式' })
  const paragraphs = body.locator('section > p')
  await replaceText(paragraphs.first(), '前の段落')
  await button(toolbar, '段落').click()
  await page.keyboard.insertText('後の段落')
  await paragraphs.first().click()
  await ribbonTab(form(page), '挿入').click()
  await button(toolbar, 'コードブロック').click()
  await expect(body.getByLabel('コードブロックの言語')).toHaveValue('markdown')
  const code = body.getByRole('textbox', { name: 'コードブロックの本文' })
  const source = '# 星図\n\n  - **採集**  \n\t記録\n\n素の行\n'
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  await page.evaluate(text => navigator.clipboard.writeText(text), source)
  await code.click()
  await page.keyboard.press('Control+v')
  await expect.poll(() => code.locator('.cm-line').allTextContents().then(lines => lines.join('\n'))).toBe(source)
  await expect.poll(() => markdownHasColor(code)).toBe(true)

  await code.press('Control+Home')
  await page.keyboard.press('ArrowLeft')
  await expect(body).toBeFocused()
  await page.keyboard.insertText('境界')
  await expect(paragraphs.first()).toHaveText('前の段落境界')
  // From inside CodeMirror, Undo must first remove the later prose edit, leaving the code intact.
  await page.keyboard.press('ArrowRight')
  await expect(code).toBeFocused()
  await page.keyboard.press('Control+z')
  await expect(paragraphs.first()).toHaveText('前の段落')
  await expect.poll(() => code.locator('.cm-line').allTextContents().then(lines => lines.join('\n'))).toBe(source)
  await code.click()
  await page.keyboard.press('Control+Shift+z')
  await expect(paragraphs.first()).toHaveText('前の段落境界')
  await code.press('Control+End')
  await page.keyboard.press('ArrowRight')
  await expect(body).toBeFocused()
  await page.keyboard.insertText('次の')
  await expect(paragraphs.last()).toHaveText('次の後の段落')

  const saved = await save(page, editPath(created.entry.key))
  expect(saved.revision).toBe('2')
  await view(page, title)
  await page.reload()
  const reader = article(page, title)
  const rendered = reader.locator('pre > code')
  await expect.poll(() => rendered.textContent()).toBe(source)
  await expect.poll(() => markdownHasColor(rendered)).toBe(true)
  expect(await rendered.evaluate(el => getComputedStyle(el).whiteSpace)).toMatch(/^(pre|pre-wrap|break-spaces)$/)
  await expect(reader).toContainText('前の段落境界')
  await expect(reader).toContainText('次の後の段落')
  const stored = await snapshot(page, saved.entry.key)
  expect(stored.body!['doc-root'].children).toContainEqual(expect.objectContaining({
    type: 'code_block', language: 'markdown', text: source,
  }))
})

test('行末のMarkdown確定を取り消し、段落内改行とリストを保存して読み直せる', async ({ page, library: _library }) => {
  const title = '入力と改行の観察'
  const created = await create(page, title)
  const body = bodyEditor(page)
  const heading = 'スプライトについて'
  const raw = '## ' + heading
  await body.locator('p').first().click()
  await page.keyboard.insertText('## ')
  const cdp = await page.context().newCDPSession(page)
  try {
    await cdp.send('Input.imeSetComposition', { text: heading, selectionStart: heading.length, selectionEnd: heading.length })
    await body.evaluate(el => el.dispatchEvent(new KeyboardEvent('keydown', {
      key: 'Enter', code: 'Enter', isComposing: true, keyCode: 229, bubbles: true, cancelable: true,
    })))
    await expect(body.locator('h2')).toHaveCount(0)
    await cdp.send('Input.insertText', { text: heading })
  } finally {
    await cdp.detach()
  }
  await expect(body.locator('p')).toHaveText(raw)
  await page.keyboard.press('Enter')
  await expect(body.locator('h2')).toHaveText(heading)
  await page.keyboard.press('Control+z')
  await expect(body.locator('p')).toHaveText(raw)
  await page.keyboard.press('Control+Shift+z')
  await expect(body.locator('h2')).toHaveText(heading)
  await page.keyboard.insertText('A')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.insertText('B')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('C')
  const paragraphs = body.locator('section:has(> h2) > p')
  await expect(paragraphs).toHaveText(['AB', 'C'])
  await expect(paragraphs.first().locator('br')).toHaveCount(1)
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('- プリン')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('リンゴ')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.insertText('青森')
  await page.keyboard.press('Enter')
  await page.keyboard.press('Enter')
  const items = ['プリン', 'リンゴ青森', '', '']
  await expect(body.locator('li')).toHaveText(items)
  await expect(body.locator('li').nth(1).locator('br')).toHaveCount(1)
  await save(page, editPath(created.entry.key))
  await view(page, title)
  await page.reload()
  const reader = article(page, title)
  await expect(reader.locator('h2')).toHaveText(heading)
  await expect(reader.locator('section:has(> h2) > details > .reader-section-body > p').first().locator('br')).toHaveCount(1)
  await expect(reader.locator('.reader-content li')).toHaveText(items)
  await expect(reader.locator('.reader-content li').nth(1).locator('br')).toHaveCount(1)
})

test('段落とリストの余白から連続削除しても、残りの本文を保存して読み直せる', async ({ page, library: _library }) => {
  const title = '余白からの編集'
  const created = await create(page, title)
  const path = editPath(created.entry.key)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await body.evaluate(el => {
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/html', '<hr><ul><li>青りんご</li><li>洋なし</li></ul><p>覚え書き</p>')
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }))
  })
  const items = body.locator('ul li')
  await expect(items).toHaveText(['青りんご', '洋なし'])
  const original = await save(page, path)
  const before = (await snapshot(page, created.entry.key)).body!['doc-root']
  const status = form(page).locator('footer').getByRole('status')
  await clickRightMargin(body.locator('hr'))
  await expect(body.locator('.ProseMirror-gapcursor')).toHaveCount(1)
  await page.keyboard.press('Delete')
  await expect(items).toHaveText(['青りんご', '洋なし'])
  await expect(status).toContainText('作業版 ' + original.revision)
  await page.keyboard.press('Delete')
  await expect(items).toHaveText(['りんご', '洋なし'])

  await clickRightMargin(body.locator('ul'))
  await page.keyboard.press('Backspace')
  await page.keyboard.press('Backspace')
  await expect(items).toHaveText(['りんご', '洋'])
  const last = body.locator('section > p')
  const box = (await last.boundingBox())!
  await page.mouse.click(box.x + 20, box.y + box.height + 5)
  await page.keyboard.press('Backspace')
  await page.keyboard.press('Backspace')
  await expect(last).toHaveText('覚え')

  await save(page, path)
  const after = (await snapshot(page, created.entry.key)).body!['doc-root']
  const originalKeys = new Set<string>(), savedKeys = new Set<string>()
  expectNodeKeys(before, originalKeys)
  expectNodeKeys(after, savedKeys)
  expect(savedKeys).toEqual(originalKeys)
  expect(after.children[0]).toEqual(before.children[0])
  expect(after.children.map(node => node.type)).toEqual(['horizontal_rule', 'list', 'paragraph'])
  await view(page, title)
  await page.reload()
  const reader = article(page, title).locator('.reader-content')
  await expect(reader.locator('hr')).toHaveCount(1)
  await expect(reader.locator('ul li')).toHaveText(['りんご', '洋'])
  await expect(reader.locator('.reader-section-body > p')).toHaveText('覚え')
})

test('空の見出しを段落に変え、リストの中間にある空項目を直接削除できる', async ({ page, library: _library }) => {
  const title = '空段落への変換'
  const created = await create(page, title)
  const path = editPath(created.entry.key)
  const body = bodyEditor(page)
  const paragraphs = body.locator('section > p')
  await paragraphs.first().click()
  await page.keyboard.insertText('先行段落')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('## 見出し')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('節の本文')
  const heading = body.locator('h2')
  const anchor = await body.locator('section:has(> h2)').getAttribute('data-anchor')
  expect(anchor).toBeTruthy()
  await selectContents(heading)
  await page.keyboard.press('Backspace')
  await expect(heading).toHaveText('')
  await page.keyboard.press('Backspace')
  await expect(heading).toHaveCount(0)
  await expect(paragraphs).toHaveText(['先行段落', '', '節の本文'])
  await save(page, path)
  const saved = await snapshot(page, created.entry.key)
  expect(saved.body!['doc-root'].children[1]).toEqual({ type: 'paragraph', key: anchor, children: [] })

  await view(page, title)
  await page.reload()
  await edit(page, '基本')
  await paragraphs.nth(1).click()
  await page.keyboard.press('Backspace')
  await page.keyboard.insertText('。')
  await expect(paragraphs).toHaveText(['先行段落。', '節の本文'])

  await paragraphs.last().click()
  await page.keyboard.press('End')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('1. 最初')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('削除する項目')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('最後')
  const items = body.locator('li > p')
  await selectContents(items.nth(1))
  await page.keyboard.press('Backspace')
  await expect(items).toHaveText(['最初', '', '最後'])
  await page.keyboard.press('Backspace')
  await expect(body.locator('ol')).toHaveCount(1)
  await expect(items).toHaveText(['最初', '最後'])
  await expect(paragraphs).toHaveText(['先行段落。', '節の本文'])
  await page.keyboard.insertText('。')
  await expect(items).toHaveText(['最初。', '最後'])
  await save(page, path)
  await view(page, title)
  await expect(article(page, title).locator('ol li')).toHaveText(['最初。', '最後'])
})

async function pasteLists(body: Locator, html: string) {
  await body.locator('p').click()
  await body.evaluate((el, html) => {
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/html', html)
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }))
  }, html)
}

function nestedLists(withFollowingItem = false) {
  const listHTML = (tag: 'ul' | 'ol') =>
    `<${tag}><li>A</li><li>B</li><li><p>C</p><${tag}><li>D</li><li>E</li>` +
    (withFollowingItem ? '<li>F</li>' : '') + `</${tag}></li></${tag}>`
  return listHTML('ul') + '<p>区切り</p>' + listHTML('ol')
}

test('連続リストの貼り付けと切り取り後も異種の境界ではカーソルだけが移る', async ({ page, library: _library }) => {
  await create(page, '連続リスト')
  const body = bodyEditor(page)
  await pasteLists(body, '<ul><li>A</li></ul><ul><li>B</li></ul><ol><li>C</li></ol>')
  const bullets = body.locator('section > ul')
  const numbers = body.locator('section > ol')
  await expect(bullets).toHaveCount(1)
  await expect(bullets.locator('li')).toHaveText(['A', 'B'])
  await selectContents(bullets.locator('p').last())
  await page.keyboard.press('Control+x')
  await expect(bullets.locator('li')).toHaveText(['A', ''])
  await page.keyboard.press('Control+z')
  await expect(bullets.locator('li')).toHaveText(['A', 'B'])
  await bullets.locator('p').last().click()
  await page.keyboard.press('End')
  await page.keyboard.press('Delete')
  await page.keyboard.insertText('前')
  await expect(numbers.locator('li')).toHaveText('前C')
  await page.keyboard.press('Home')
  await page.keyboard.press('Backspace')
  await page.keyboard.insertText('後')
  await expect(bullets.locator('li')).toHaveText(['A', 'B後'])
  await expect(numbers.locator('li')).toHaveText('前C')
})

test('Eを一段戻して削除するとCの下にDとFが並び、保存後もキーと階層を保つ', async ({ page, library: _library }) => {
  const title = '子リストの引き継ぎ'
  const created = await create(page, title)
  const body = bodyEditor(page)
  await pasteLists(body, nestedLists(true))
  const path = editPath(created.entry.key)
  await save(page, path)
  const expected = (await snapshot(page, created.entry.key)).body!['doc-root']
  for (const [index, tag] of [[0, 'ul'], [2, 'ol']] as const) {
    const outer = body.locator(`section > ${tag} > li`)
    const children = outer.nth(2).locator(`:scope > ${tag} > li > p`)
    await expect(children).toHaveText(['D', 'E', 'F'])
    await children.nth(1).click()
    await page.keyboard.press('End')
    await page.keyboard.press('Shift+Tab')
    await expect(outer.locator(':scope > p')).toHaveText(['A', 'B', 'C', 'E'])
    await expect(outer.last().locator(`:scope > ${tag} > li > p`)).toHaveText('F')
    await page.keyboard.press('Backspace')
    await expect(outer.last().locator(':scope > p')).toHaveText('')
    await page.keyboard.press('Backspace')
    await expect(outer).toHaveCount(3)
    await expect(children).toHaveText(['D', 'F'])
    expect(await children.first().evaluate(el => el.contains(getSelection()?.focusNode ?? null) &&
      getSelection()?.focusOffset === 1)).toBe(true)
    await page.keyboard.press('Control+z')
    await expect(outer.last().locator(`:scope > ${tag} > li > p`)).toHaveText('F')
    await page.keyboard.press('Control+Shift+z')
    await expect(children).toHaveText(['D', 'F'])

    const list = expected.children[index]
    if (list.type !== 'list') throw Error('Missing outer list')
    const nested = list.children[2].children[1]
    if (nested.type !== 'list') throw Error('Missing nested list')
    nested.children.splice(1, 1)
  }
  await save(page, path)
  const saved = (await snapshot(page, created.entry.key)).body!['doc-root']
  expectNodeKeys(saved, new Set())
  expect(saved).toEqual(expected)
  await view(page, title)
  await page.reload()
  const reader = article(page, title).locator('.reader-content')
  for (const tag of ['ul', 'ol']) {
    const outer = reader.locator(`.reader-section-body > ${tag} > li`)
    await expect(outer).toHaveCount(3)
    await expect(outer.last().locator(`:scope > ${tag} > li`)).toHaveText(['D', 'F'])
  }
})

test('入れ子の空項目をBackspaceで一段戻して段落に変え、保存して読み直せる', async ({ page, library: _library }) => {
  const title = 'リストのネスト解除'
  const created = await create(page, title)
  const body = bodyEditor(page)
  await pasteLists(body, nestedLists())

  for (const tag of ['ul', 'ol'] as const) {
    const list = body.locator('section > ' + tag)
    const outer = list.locator(':scope > li > p')
    const nested = list.locator(`:scope > li > ${tag} > li > p`)
    await nested.last().click()
    await page.keyboard.press('End')
    await page.keyboard.press('Backspace')
    await expect(nested).toHaveText(['D', ''])
    await expect(outer).toHaveText(['A', 'B', 'C'])

    await page.keyboard.press('Backspace')
    await expect(nested).toHaveText(['D'])
    await expect(outer).toHaveText(['A', 'B', 'C', ''])
    await page.keyboard.press('Backspace')
    await expect(outer).toHaveText(['A', 'B', 'C'])
    const afterList = body.locator('section > ' + tag + ' + p')
    await expect(afterList).toHaveText('')
    await page.keyboard.insertText(tag + 'の次の段落')
    await expect(afterList).toHaveText(tag + 'の次の段落')
  }

  await save(page, editPath(created.entry.key))
  const saved = (await snapshot(page, created.entry.key)).body!['doc-root']
  expectNodeKeys(saved, new Set())
  expect(saved.children.map(node => node.type)).toEqual(['list', 'paragraph', 'paragraph', 'list', 'paragraph'])
  await view(page, title)
  await page.reload()
  const reader = article(page, title).locator('.reader-content')
  for (const tag of ['ul', 'ol'] as const) {
    await expect(reader.locator(`.reader-section-body > ${tag} > li > p`)).toHaveText(['A', 'B', 'C'])
    await expect(reader.locator(`.reader-section-body > ${tag} > li > ${tag} > li`)).toHaveText('D')
    await expect(reader.locator(`.reader-section-body > ${tag} + p`)).toHaveText(tag + 'の次の段落')
  }
})

test('表セルを Enter と Shift+Enter で上下に移動し、Alt+Enter の改行を保存する', async ({ page, library: _library }) => {
  const title = '表セルの入力と移動'
  const created = await create(page, title)
  const body = bodyEditor(page)
  await body.locator('p').first().click()
  await body.evaluate(el => {
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/html', '<table><thead><tr><th colspan="2">先頭</th><th>右</th></tr></thead>'
      + '<tbody><tr><td rowspan="2">左</td><td colspan="2">中</td></tr><tr><td colspan="2"><strong>末尾</strong></td></tr></tbody></table>')
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }))
  })
  const cells = body.locator('table :is(th, td)')
  const labels = ['先頭', '右', '左', '中', '末尾']
  await expect(cells).toHaveText(labels)
  await cells.nth(1).click()
  for (const [key, i] of [['Enter', 3], ['Enter', 4], ['Enter', 4],
    ['Shift+Enter', 3], ['Shift+Enter', 0], ['Shift+Enter', 0]] as const) {
    await page.keyboard.press(key)
    await expect.poll(() => cells.nth(i).evaluate(el => {
      const selection = getSelection()
      if (!selection?.isCollapsed || !el.contains(selection.anchorNode)) return false
      const preceding = document.createRange()
      preceding.selectNodeContents(el)
      preceding.setEnd(selection.anchorNode!, selection.anchorOffset)
      return preceding.toString() === ''
    })).toBe(true)
  }
  await expect(cells).toHaveText(labels)
  const last = cells.last()
  const keytips = form(page).locator('.richtext-keytip')
  await last.click()
  await page.keyboard.press('End')
  await page.keyboard.press('Alt')
  await expect(keytips.first()).toBeVisible()
  await page.keyboard.press('Escape')
  await page.keyboard.down('Alt')
  await page.waitForTimeout(550)
  await page.keyboard.up('Alt')
  await expect(keytips).toHaveCount(0)
  await expect(cells).toHaveText(labels)
  await expect(last.locator('strong br')).toHaveCount(0)
  await page.keyboard.press('Alt+t')
  await expect(ribbonTab(form(page), 'テーブル編集')).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Escape')

  await page.keyboard.down('Alt')
  await page.waitForTimeout(550)
  await page.keyboard.press('Enter')
  await page.keyboard.up('Alt')
  await expect(keytips).toHaveCount(0)
  await expect(body).toBeFocused()
  await page.keyboard.insertText('続き')
  await expect(last).toHaveText('末尾続き')
  await expect(last.locator('strong br')).toHaveCount(1)
  await expect(body.locator('table tr')).toHaveCount(3)

  await save(page, editPath(created.entry.key))
  await view(page, title)
  await page.reload()
  const savedCell = article(page, title).getByRole('cell', { name: /末尾\s*続き/ })
  await expect(savedCell.locator('strong br')).toHaveCount(1)
})

test('基本タブのキー列で段落と行内コードを選び、Escで本文に戻る', async ({ page, library: _library }) => {
  await create(page, 'リボンキーの観察')
  const editor = form(page)
  const body = bodyEditor(page)
  const first = body.locator('p').first()
  await replaceText(first, '青いスプライト')
  await selectContents(first)
  await page.keyboard.press('Alt')
  await page.keyboard.press('b')
  await page.keyboard.press('e')
  await page.keyboard.press('2')
  await expect(first.locator('strong')).toHaveText('青いスプライト')
  await page.keyboard.press('Alt+1')
  await page.keyboard.press('g')
  await page.keyboard.press('p')
  await expect(first.locator('code')).toHaveText('青いスプライト')
  await page.keyboard.press('Alt+1')
  await page.keyboard.press('c')
  await page.keyboard.press('2')
  await expect(first.locator('s')).toHaveText('青いスプライト')
  await page.keyboard.press('Alt+1')
  await page.keyboard.press('p')
  await page.keyboard.press('p')
  await expect(body.locator('p')).toHaveCount(2)
  await page.keyboard.press('Alt')
  await page.keyboard.press('1')
  await page.keyboard.press('p')
  await page.keyboard.press('Escape')
  await expect(body).toBeFocused()
  await page.keyboard.insertText('復帰')
  await expect(body.locator('p').last()).toHaveText('復帰')
  await page.keyboard.press('Alt+3')
  await expect(ribbonTab(editor, 'テーブル編集')).toBeDisabled()
  await expect(ribbonTab(editor, '基本')).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Alt+1')
  await page.keyboard.press('0')
  await page.keyboard.press('h')
  const levels = editor.getByRole('listbox', { name: '見出し' })
  await expect(levels.getByRole('option')).toHaveCount(6)
  await page.keyboard.press('Home')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(body.locator('h2')).toHaveText('復帰')
  await page.keyboard.press('Alt')
  await page.keyboard.press('d')
  await expect(ribbonTab(editor, '文書')).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Alt+2')
  await expect(ribbonTab(editor, '挿入')).toHaveAttribute('aria-selected', 'true')
})

test('書式と改行を含む行を別文書に挿入し、列の拡張ごと取り消してから範囲の下にも追加できる', async ({ page, library }) => {
  const sourceTitle = '表のコピー元'
  const source = await create(page, sourceTitle)
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  await page.evaluate(async () => {
    const html = '<table><tr><td><strong>春<br>夏</strong></td><td>秋</td><td>冬</td></tr></table>'
    await navigator.clipboard.write([new ClipboardItem({
      'text/html': new Blob([html], { type: 'text/html' }),
      'text/plain': new Blob(['春\n夏\t秋\t冬'], { type: 'text/plain' }),
    })])
  })
  const body = bodyEditor(page)
  await body.locator('p').first().click()
  await page.keyboard.press('Control+v')
  const sourceCell = body.locator('td').first()
  await expect(sourceCell.locator('strong br')).toHaveCount(1)
  await save(page, editPath(source.entry.key))
  await page.evaluate(() => navigator.clipboard.writeText('行のコピー前'))
  const action = (name: string) => page.getByRole('menuitem', { name, exact: true })
  await sourceCell.click({ button: 'right' })
  await expect(action('コピー')).toBeVisible()
  await action('行の操作').click()
  await action('行をコピー').click()
  await expect.poll(() => page.evaluate(async () => {
    const [clip] = await navigator.clipboard.read()
    return clip.types.includes('text/html') ? (await clip.getType('text/html')).text() : ''
  })).toContain('冬')
  await view(page, sourceTitle)
  const destTitle = '表の挿入先'
  const dest = await create(page, destTitle)
  await body.locator('p').first().click()
  await ribbonTab(form(page), '挿入').click()
  await button(form(page), '表を挿入').click()
  const rows = body.locator('table tr')
  const target = rows.nth(1).locator('td').first()
  await target.click()
  await page.keyboard.press('Alt+t')
  await expect(ribbonTab(form(page), 'テーブル編集')).toHaveAttribute('aria-selected', 'true')
  await expect(target).toHaveClass(/table-cell-active/)
  await expect(target).toHaveCSS('background-color', 'rgb(255, 255, 255)')
  await page.keyboard.press('Escape')
  await target.hover()
  await expect(target).toHaveClass(/table-cell-hover/)
  await expect(target).toHaveCSS('background-color', 'rgb(255, 255, 255)')
  await expect(rows.first().locator('th').first()).toHaveClass(/table-column-hover/)
  await expect(rows.nth(1).locator('td').last()).toHaveClass(/table-row-hover/)
  await expect(rows.first().locator('th').last()).not.toHaveClass(/hover/)
  await replaceText(target, '元の行')
  await target.click({ button: 'right' })
  await action('行の操作').click()
  await action('クリップボードの行を挿入').click()
  await expect(rows).toHaveCount(3)
  await expect(rows.first().locator('th')).toHaveCount(3)
  await expect(rows.nth(1).locator('td')).toHaveText(['春夏', '秋', '冬'])
  await expect(rows.nth(1).locator('strong br')).toHaveCount(1)
  await expect(rows.last().locator('td')).toHaveText(['元の行', '', ''])
  await page.keyboard.press('Control+z')
  await expect(rows).toHaveCount(2)
  await expect(rows.first().locator('th')).toHaveCount(2)
  await page.keyboard.press('Control+Shift+z')
  await expect(rows).toHaveCount(3)
  await rows.last().locator('td').last().click()
  await rows.nth(1).locator('td').nth(1).click({ modifiers: ['Shift'] })
  await expect(body.locator('.table-cell-selected')).toHaveText(['秋', '冬', '', ''])
  await page.keyboard.press('Shift+F10')
  await action('行の操作').click()
  await action('クリップボードの行を追加').click()
  await expect(rows).toHaveCount(4)
  await expect(rows.last().locator('td').nth(1)).toHaveClass(/table-cell-active/)
  await save(page, editPath(dest.entry.key))
  await view(page, destTitle)
  await page.reload()
  const rendered = article(page, destTitle).locator('tr')
  await expect(rendered).toHaveCount(4)
  for (const index of [1, 3]) {
    await expect(rendered.nth(index).locator('td')).toHaveText(['春夏', '秋', '冬'])
    await expect(rendered.nth(index).locator('strong br')).toHaveCount(1)
  }
  await expect(rendered.nth(2).locator('td')).toHaveText(['元の行', '', ''])
  const sourceTable = (await snapshot(page, source.entry.key)).body!['doc-root'].children.find(b => b.type === 'table')!
  const destTable = (await snapshot(page, dest.entry.key)).body!['doc-root'].children.find(b => b.type === 'table')!
  const sourceKeys = new Set<string>(), destKeys = new Set<string>()
  expectNodeKeys(sourceTable, sourceKeys)
  expectNodeKeys(destTable, destKeys)
  expect([...sourceKeys].some(key => destKeys.has(key))).toBe(false)
})

test('書式なし貼り付けとクリップボード拒否時の切り取りを本文メニューから操作できる', async ({ page, library }) => {
  await create(page, 'クリップボードの観察')
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  const body = bodyEditor(page)
  const paragraph = body.locator('p').first()
  const item = (name: string) => page.getByRole('menuitem', { name, exact: true })
  await page.evaluate(async () => {
    await navigator.clipboard.write([new ClipboardItem({
      'text/html': new Blob(['<strong>観察</strong>'], { type: 'text/html' }),
      'text/plain': new Blob(['観察'], { type: 'text/plain' }),
    })])
  })
  await paragraph.click()
  await page.keyboard.press('Shift+F10')
  await item('書式なし貼り付け').click()
  await expect(paragraph).toHaveText('観察')
  await expect(paragraph.locator('strong')).toHaveCount(0)
  const marks = [['斜体', 'i'], ['太字', 'strong'], ['傍点', 'em'], ['小字', 'small'], ['打ち消し線', 's']]
  for (const [label, tag] of marks) {
    await selectContents(paragraph)
    await page.keyboard.press('Shift+F10')
    await item(label).click()
    await expect(paragraph.locator(tag)).toHaveText('観察')
  }
  await page.evaluate(() => navigator.clipboard.writeText('選択の前'))
  await selectContents(paragraph)
  await paragraph.locator('s').click({ button: 'right' })
  await item('コピー').click()
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('観察')
  await selectContents(paragraph)
  await body.locator('h1').click({ button: 'right' })
  await expect(item('コピー')).toBeDisabled()
  await page.keyboard.press('Escape')
  await expect.poll(() => body.locator('h1').evaluate(heading => heading.contains(getSelection()?.anchorNode ?? null))).toBe(true)
  await selectContents(paragraph)
  await page.evaluate(() => Object.defineProperty(navigator.clipboard, 'write', {
    configurable: true, value: () => Promise.reject(new DOMException('denied', 'NotAllowedError')),
  }))
  await page.keyboard.press('Shift+F10')
  await item('切り取り').click()
  await expect(paragraph).toHaveText('観察')
  await expect(body).toBeFocused()
  await page.keyboard.press('Control+x')
  await expect(paragraph).toBeEmpty()
  await page.keyboard.press('Shift+F10')
  await item('貼り付け').click()
  await expect(paragraph).toHaveText('観察')
  for (const [, tag] of marks) await expect(paragraph.locator(tag)).toHaveText('観察')
})

test('結合をまたぐ行は保護し、縦結合を含む列を切り取って高さの違う表に挿入する', async ({ page, library }) => {
  await create(page, '結合セルの列操作')
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  await page.evaluate(() => navigator.clipboard.writeText('結合行の切り取り前'))
  const body = bodyEditor(page)
  await body.locator('p').click()
  await body.evaluate(el => {
    const clip = new DataTransfer()
    clip.setData('text/html', '<table><tr><td>上</td><td>甲</td></tr><tr><td rowspan="2">下</td><td>乙</td></tr>'
      + '<tr><td>丙</td></tr></table><p>区切り</p><table><tr><td>元</td></tr></table>')
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: clip, bubbles: true, cancelable: true }))
  })
  const tables = body.locator('table')
  await expect(tables).toHaveCount(2)
  const source = tables.first(), dest = tables.last()
  async function operate(cell: Locator, axis: string, command: string) {
    await cell.click({ button: 'right' })
    await page.getByRole('menuitem', { name: axis + 'の操作', exact: true }).click()
    await page.getByRole('menuitem', { name: command, exact: true }).click()
  }
  const merged = source.locator('td[rowspan="2"]')
  await operate(merged, '行', '行を切り取り')
  await expect(form(page).getByRole('alert')).toContainText('結合')
  await expect(merged).toHaveClass(/table-cell-warning/)
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('結合行の切り取り前')
  await operate(merged, '列', '列を切り取り')
  await expect(source.locator('td')).toHaveText(['甲', '乙', '丙'])
  await operate(dest.locator('td'), '列', 'クリップボードの列を挿入')
  await expect(dest.locator('tr')).toHaveCount(3)
  await expect(dest.locator('tr').first().locator('td')).toHaveText(['上', '元'])
  await expect(dest.locator('td[rowspan="2"]')).toHaveText('下')
  await page.keyboard.press('Control+z')
  await expect(dest.locator('td')).toHaveText(['元'])
  await page.keyboard.press('Control+z')
  await expect(merged).toHaveText('下')
  const original = dest.getByRole('cell', { name: '元', exact: true })
  await operate(original, '行', '行を切り取り')
  await expect(dest.locator('tr')).toHaveCount(0)
  const emptyTable = bodyEditor(page).locator('.reader-table').last()
  await emptyTable.click({ button: 'right' })
  await page.getByRole('menuitem', { name: '行の操作', exact: true }).click()
  await expect(page.getByRole('menuitem', { name: '行を切り取り', exact: true })).toBeDisabled()
  await page.getByRole('menuitem', { name: 'クリップボードの行を挿入', exact: true }).click()
  await expect(original).toHaveText('元')
  await operate(original, '行', '空の行を挿入')
  await operate(original, '列', '空の列を挿入')
  await expect(dest.locator('tr').first().locator('td')).toHaveText(['', ''])
  await expect(dest.locator('tr').last().locator('td')).toHaveText(['', '元'])
})

test('要約・概要のゲージと検索の代表文が保存した内容に追従する', async ({ page, library }) => {
  await entry(tree(page), money.title).dblclick()
  await edit(page)
  await page.setViewportSize({ width: 390, height: 760 })
  const info = form(page).getByRole('tabpanel', { name: '文書', exact: true })
  const summary = info.getByRole('textbox', { name: /一言要約/ })
  const overview = info.getByRole('textbox', { name: /概要/ })
  const saveButton = button(form(page), '保存')
  await summary.fill('森'.repeat(40))
  await expect(info.getByRole('meter', { name: /一言要約/ })).toHaveAttribute('value', '80')
  await summary.fill('森'.repeat(40) + 'a')
  await expect(summary).toHaveAttribute('aria-invalid', 'true')
  await expect(saveButton).toBeDisabled()
  await summary.fill('')
  const ime = await page.context().newCDPSession(page)
  try {
    await ime.send('Input.imeSetComposition', { text: 'もり', selectionStart: 2, selectionEnd: 2 })
    await expect(summary).toHaveValue('もり')
    await ime.send('Input.insertText', { text: '森の精霊が使う通貨' })
  } finally {
    await ime.detach()
  }
  await expect(summary).toHaveValue('森の精霊が使う通貨')
  await overview.fill('# ' + 'あ'.repeat(300))
  await expect(info.getByRole('meter', { name: /概要/ })).toHaveAttribute('value', '600')
  await expect(saveButton).toBeEnabled()
  await overview.fill('# ' + 'あ'.repeat(300) + 'a')
  await expect(overview).toHaveAttribute('aria-invalid', 'true')
  await expect(saveButton).toBeDisabled()
  const md = '# ああああ\n\n![森の地図](map.png)\n\n[生態](sarcdoc:' + life.key + ')'
  await overview.fill(md)
  await expect(info.getByRole('meter', { name: /概要/ })).toHaveAttribute('value', '20')
  await save(page, editPath(money.key))
  expect((await snapshot(page, money.key)).overview_markdown).toBe(md)
  await view(page, money.title)
  await expect(header(page)).toContainText('森の精霊が使う通貨')
  const rendered = page.getByRole('region', { name: '概要', exact: true })
  const heading = rendered.getByRole('heading', { name: 'ああああ' })
  await expect(heading).toBeVisible()
  await expect(rendered.getByText('森の地図', { exact: true })).toBeVisible()
  await expect(rendered.locator('img')).toHaveCount(0)
  expect(await heading.evaluate(el => getComputedStyle(el).fontSize)).toBe(
    await rendered.locator('p').first().evaluate(el => getComputedStyle(el).fontSize))
  await rendered.getByRole('link', { name: '生態' }).click()
  await expect(header(page)).toContainText(life.title)
  await page.setViewportSize({ width: 1000, height: 640 })
  const hit = entry(await search(page, '受け取る'), money.title)
  await expect(hit).toContainText('森の精霊が使う通貨')
  await hit.click()
  await expect(article(page, money.title).locator('[data-anchor="' + money.anchor + '"]')).toBeInViewport()
  await edit(page)
  await summary.fill('')
  await save(page, editPath(money.key))
  await view(page, money.title)
  const fallback = entry(await search(page, '受け取る'), money.title)
  await expect(fallback).toContainText('森の地図')
  await fallback.click()
  await edit(page)
  await overview.fill('')
  await save(page, editPath(money.key))
  await view(page, money.title)
  await expect(entry(await search(page, '受け取る'), money.title)).toContainText('受け取るもの')
  expect(new URL(page.url()).origin).toBe(library.url)
})

test('要約・概要の計測中は表示を保ち、最新の応答だけを反映する', async ({ page, library }) => {
  expect(new URL(page.url()).origin).toBe(library.url)
  type MeasurementControl = { hold: boolean; replies: (() => void)[] }
  type TestWindow = typeof window & { measurementControl: MeasurementControl }
  await page.evaluate(() => {
    const control: MeasurementControl = { hold: false, replies: [] }
    Object.assign(window, { measurementControl: control })
    window.Worker = class extends Worker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options)
        this.addEventListener('message', event => {
          if (!control.hold) return
          event.stopImmediatePropagation()
          control.replies.push(() => this.onmessage?.(event))
        })
      }
    }
  })
  const replyCount = () => page.evaluate(() => (window as TestWindow).measurementControl.replies.length)
  const release = (index: number) => page.evaluate(i => (window as TestWindow).measurementControl.replies[i](), index)

  await entry(tree(page), money.title).dblclick()
  await edit(page)
  const info = form(page).getByRole('tabpanel', { name: '文書', exact: true })
  const summary = info.getByRole('textbox', { name: /一言要約/ })
  const overview = info.getByRole('textbox', { name: /概要/ })
  const summaryMeter = info.getByRole('meter', { name: /一言要約/ })
  const overviewMeter = info.getByRole('meter', { name: /概要/ })
  const saveButton = button(form(page), '保存')
  await summary.fill('森')
  await overview.fill('# 旧見出し')
  await expect(summaryMeter).toHaveAttribute('value', '2')
  await expect(overviewMeter).toHaveAttribute('value', '8')
  await info.getByText('概要のプレビュー', { exact: true }).click()
  const preview = info.locator('.description-preview')
  await expect(preview.getByRole('heading', { name: '旧見出し' })).toBeVisible()
  const originalMeter = await summaryMeter.elementHandle()

  await page.evaluate(() => { (window as TestWindow).measurementControl.hold = true })
  await summary.fill('古い応答')
  await expect.poll(replyCount).toBe(1)
  await summary.fill('最新の要約')
  await expect.poll(replyCount).toBe(2)
  await overview.fill('# 新')
  await expect.poll(replyCount).toBe(3)

  await expect(summaryMeter).toBeVisible()
  await expect(summaryMeter).toHaveAttribute('value', '2')
  await expect(overviewMeter).toHaveAttribute('value', '8')
  await expect(preview.getByRole('heading', { name: '旧見出し' })).toBeVisible()
  await expect(saveButton).toBeDisabled()

  await release(1)
  await expect(summaryMeter).toHaveAttribute('value', '10')
  await release(0)
  await release(2)
  await expect(overviewMeter).toHaveAttribute('value', '2')
  await expect(preview.getByRole('heading', { name: '新' })).toBeVisible()
  await expect(summaryMeter).toHaveAttribute('value', '10')
  expect(await originalMeter?.evaluate(meter => meter.isConnected && meter.getAttribute('value') === '10')).toBe(true)
  await expect(saveButton).toBeEnabled()

  await summary.fill('あ'.repeat(41))
  await expect.poll(replyCount).toBe(4)
  await summary.fill('')
  await expect(summaryMeter).toHaveAttribute('value', '0')
  await release(3)
  await expect(summaryMeter).toHaveAttribute('value', '0')
  await expect(saveButton).toBeEnabled()
})

test('Pageのタグを選択・作成し、幅に合わせて展開して保存する', async ({ page, library }) => {
  await page.setViewportSize({ width: 1500, height: 900 })
  await seedTags(page, library)
  await entry(tree(page), life.title).dblclick()
  await edit(page)
  const field = form(page).getByRole('region', { name: 'タグ', exact: true })
  const list = field.getByRole('list', { name: '割り当てるタグ' })
  await expect(list).toContainText('タグなし')
  await expect(field.getByRole('button', { name: 'すべてのタグを表示' })).toBeHidden()

  await button(field, 'タグを選択').click()
  const picker = page.getByRole('dialog', { name: 'タグを選択' })
  await expect(picker.getByRole('checkbox')).toHaveCount(3)
  await picker.getByRole('checkbox', { name: /公開タグ/ }).check()
  await button(picker, '完了').click()
  const names = ['取材中の場面で使う設定資料', '全作品で共通する登場人物の分類']
  for (const [index, scope] of ['book', 'workshop'].entries()) {
    await button(field, '新規タグを作成').click()
    const dialog = page.getByRole('dialog', { name: '新規タグの作成' })
    await dialog.getByRole('combobox', { name: 'タグの有効範囲' }).selectOption(scope)
    await dialog.getByRole('textbox', { name: 'タイトル', exact: true }).fill(names[index])
    await button(dialog, '作成').click()
    await expect(dialog).toBeHidden()
    await expect(list.getByText(names[index], { exact: true })).toBeVisible()
  }
  // Creation updates the catalog immediately. Only Save publishes the Page's draft membership.
  const headerPath = '/api/v1/document-header?key=' + life.key
  expect((await read(page, headerPath, 'documentHeader')).tags).toHaveLength(0)
  const expand = field.getByRole('button', { name: 'すべてのタグを表示' })
  await expect(expand).toBeHidden()
  await page.setViewportSize({ width: 390, height: 800 })
  await expand.click()
  for (const name of ['公開タグ', ...names]) await expect(list.getByText(name, { exact: true })).toBeVisible()
  await expect(field.getByRole('button', { name: 'タグを折りたたむ' })).toHaveAttribute('aria-expanded', 'true')
  await page.setViewportSize({ width: 1500, height: 900 })
  await expect(field.getByRole('button', { name: /タグを折りたたむ|すべてのタグを表示/ })).toBeHidden()
  await save(page, editPath(life.key))
  const saved = (await read(page, headerPath, 'documentHeader')).tags
  expect(saved.map(tag => [tag.title, tag.scope])).toEqual(expect.arrayContaining([
    ['公開タグ', 'global'], [names[0], 'book'], [names[1], 'workshop'],
  ]))
  await page.reload()
  await documentTab(page).click()
  await expect(list.getByText(names[0], { exact: true })).toBeVisible()
  await button(field, '公開タグの割り当てを解除').click()
  await save(page, editPath(life.key))
  await view(page, life.title)
  const assigned = header(page).getByRole('list', { name: '付与タグ' })
  await expect(assigned.getByRole('button')).toHaveCount(2)
  await assigned.getByRole('button', { name: names[0] + ' Book Local Tag' }).click()
  await expect(relatedTitle(page, life.title)).toBeVisible()
})

test('水平線をボタンと記法で挿入し、保存・閲覧・再編集・削除・取消ができる', async ({ page, library: _library }) => {
  const title = '区切りのある記録'
  const created = await create(page, title)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await ribbonTab(form(page), '挿入').click()
  for (const name of ['テーブル', 'コード', '分割線', '枠', '画像']) {
    await expect(form(page).getByRole('group', { name, exact: true })).toBeVisible()
  }
  await button(form(page), '水平線').click()
  await expect(body.locator('hr')).toHaveCount(1)
  await expect(body.locator('p')).toHaveCount(0)
  await page.keyboard.insertText('中間')
  await page.keyboard.press('Enter')
  await page.keyboard.insertText('---')
  await page.keyboard.press('Enter')
  await expect(body.locator('hr')).toHaveCount(2)
  await page.keyboard.press('Control+z')
  await expect(body.locator('p').last()).toHaveText('---')
  await page.keyboard.press('Control+Shift+z')
  await expect(body.locator('hr')).toHaveCount(2)
  await expect(body.locator('.ProseMirror-gapcursor')).toHaveCount(1)
  await page.keyboard.insertText('末尾')
  await expect(body.locator('hr')).toHaveCount(2)
  await expect(body.locator('p')).toHaveText(['中間', '末尾'])
  await save(page, editPath(created.entry.key))
  const stored = (await snapshot(page, created.entry.key)).body!
  expect(stored.schema_version).toBe(10)
  expect(stored['doc-root'].children.map(block => block.type)).toEqual(['horizontal_rule', 'paragraph', 'horizontal_rule', 'paragraph'])
  expectNodeKeys(stored['doc-root'], new Set())
  await view(page, title)
  await page.reload()
  await expect(article(page, title).locator('hr')).toHaveCount(2)
  await edit(page, '基本')
  await body.locator('hr').last().click({ button: 'right' })
  await page.getByRole('menuitem', { name: '削除', exact: true }).click()
  await expect(body.locator('hr')).toHaveCount(1)
  await page.keyboard.press('Control+z')
  await expect(body.locator('hr')).toHaveCount(2)
  await expect(body.locator('p')).toHaveText(['中間', '末尾'])
  expect(await page.evaluate(() => 'sousarcDebug' in window)).toBe(false)
})

test('文末の空コードを削除し、表とコードの後ろに追記した本文を保存して読み直す', async ({ page, library: _library }) => {
  const title = 'ブロックの後の入力'
  const created = await create(page, title)
  const path = editPath(created.entry.key)
  const body = bodyEditor(page)
  const toolbar = form(page).getByRole('toolbar', { name: '本文の書式' })
  const code = body.getByRole('textbox', { name: 'コードブロックの本文' })
  const after = async (block: Locator) => {
    await clickRightMargin(block)
    await expect(body.locator('.ProseMirror-gapcursor')).toHaveCount(1)
  }
  await body.locator('p').click()
  await ribbonTab(form(page), '挿入').click()
  await button(toolbar, 'コードブロック').click()
  await code.click()
  await page.keyboard.press('Backspace')
  await expect(code).toHaveCount(0)
  await expect(body.locator('h1')).toHaveText('本文')
  await page.keyboard.press('Control+z')
  await expect(code).toHaveCount(1)
  await after(body.locator('.sousarc-code'))
  await button(toolbar, '表を挿入').click()
  await after(body.locator('.reader-table'))
  await page.keyboard.insertText('追記')
  await save(page, path)
  const original = (await snapshot(page, created.entry.key)).body!['doc-root']
  expect(original.children.map(n => n.type)).toEqual(['code_block', 'table', 'paragraph'])
  expectNodeKeys(original, new Set())
  await code.click()
  await page.keyboard.insertText('残すコード')
  await body.locator('td').first().click({ button: 'right' })
  await page.getByRole('menuitem', { name: '削除', exact: true }).click()
  await expect(body.locator('table')).toHaveCount(0)
  await save(page, path)
  await view(page, title)
  await page.reload()
  const reader = article(page, title)
  await expect(reader.locator('pre > code')).toHaveText('残すコード')
  await expect(reader.locator('table')).toHaveCount(0)
  await expect(reader.locator('.reader-content p')).toHaveText('追記')
  const stored = (await snapshot(page, created.entry.key)).body!['doc-root']
  expect(stored.children).toEqual([{ ...original.children[0], text: '残すコード' }, original.children[2]])
})

test('ログアウトで下書きを削除中に文書の認証が切れても別のタブに通知する', async ({ page, library }) => {
  const other = await page.context().newPage()
  await other.goto(library.url)
  await expect(tree(other)).toBeVisible()
  // Reproduce the reader's 401 notification while the IndexedDB transaction
  // is open, without relying on the relative speed of two HTTPS responses.
  await other.evaluate(() => {
    const remove = IDBObjectStore.prototype.delete
    IDBObjectStore.prototype.delete = function (key) {
      const request = remove.call(this, key)
      if (this.name === 'drafts' && key instanceof IDBKeyRange) {
        IDBObjectStore.prototype.delete = remove
        sessionStorage.setItem('expiry-during-logout', '1')
        window.dispatchEvent(new Event('sousarc-session-expired'))
      }
      return request
    }
  })
  await chooseAccountAction(other, 'ログアウト')
  await expect(account(other).getByLabel('利用者 ID')).toBeVisible()
  expect(await other.evaluate(() => sessionStorage.getItem('expiry-during-logout'))).toBe('1')
  await expect(account(page).getByLabel('利用者 ID')).toBeVisible()
})
