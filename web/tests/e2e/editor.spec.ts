import { test as base, expect, type Locator, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import type { DocumentHeader, EditSnapshot, SaveReceipt, Tree } from '../../src/reader/types.ts'
import { account, button, enablePasskey, saveRecoveryCodes } from './auth-helpers.ts'
import { startHarness } from './harness.ts'

const owner = 'sprite-owner'
const book = { key: '01a1cdde-1b0b-7a36-8d65-29143df2e2f1', title: 'スプライト設定', id: 'sprites-ideas' }
const life = { key: '01a1cdde-1b0b-7b0c-a925-b85f03a58d77', title: 'スプライトの生態', id: 'sprites-life' }
const money = { key: '01a1cdde-1b0b-7fde-8102-7cfcf0df912f', title: 'スプライトの通貨', anchor: '_FbFaMe64-c' }
const editPath = (key: string) => '/api/v1/documents/' + key + '/edit'
const createPath = '/api/v1/pages'
const header = (container: Page | Locator) => container.getByRole('group', { name: '文書情報', exact: true })
const form = (container: Page | Locator) => container.getByRole('form', { name: /^(子ページ作成|文書の編集)$/ })
const titleField = (container: Page | Locator) => form(container).getByRole('textbox', { name: '文書タイトル' })
const tree = (page: Page) => page.getByRole('list', { name: 'SousARCの文書ツリー' })
const entry = (list: Locator, title: string) => list.getByRole('button').filter({ has: list.page().getByText(title, { exact: true }) })
const bodyEditor = (container: Page | Locator) => form(container).getByRole('textbox', { name: '本文', exact: true })
const article = (container: Page | Locator, name: string) => container.getByRole('article', { name, exact: true })

async function register(page: Page, url: string, id: string) {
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
  await expect(button(page, 'ログアウト')).toBeVisible()
}

type Harness = Awaited<ReturnType<typeof startHarness>>
const test = base.extend<{ library: Harness }>({
  library: async ({ page }, use, info) => {
    const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
    try {
      await register(page, harness.url, owner)
      await harness.seed(owner)
      await page.reload()
      await expect(article(page, book.title).getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
      await use(harness)
    } finally {
      await harness.close()
    }
  },
})
test.use({ trace: 'off', screenshot: 'off', video: 'off' })

// Decode the actual server bytes with the generated bindings from the same web build as the reader.
async function loadWire() {
  const moduleUrl = new URL('../../src/generated/sousarc_ssdf.js', import.meta.url)
  const bindings = await import(moduleUrl.href) as {
    initSync(options: { module: Uint8Array }): unknown
    decode(kind: string, bytes: Uint8Array): unknown
    encode_write(kind: string, value: unknown): Uint8Array
  }
  bindings.initSync({ module: await readFile(new URL('sousarc_ssdf_bg.wasm', moduleUrl)) })
  return bindings
}
let bindings: ReturnType<typeof loadWire> | undefined
const wire = () => bindings ??= loadWire()
type ReadModels = { editSnapshot: EditSnapshot; documentHeader: DocumentHeader; tree: Tree }
async function read<K extends keyof ReadModels>(page: Page, path: string, kind: K): Promise<ReadModels[K]> {
  const response = await page.request.get(new URL(path, page.url()).href)
  expect(response.status()).toBe(200)
  expect(response.headers()['content-type']).toContain('application/msgpack')
  return (await wire()).decode(kind, await response.body()) as ReadModels[K]
}
const snapshot = (page: Page, key: string) => read(page, editPath(key), 'editSnapshot')

type KeyedNode = { key?: string; anchor?: string; children?: KeyedNode[] }
function expectNodeKeys(node: KeyedNode, seen: Set<string>) {
  const key = node.anchor ?? node.key ?? ''
  expect(key).toMatch(/^[A-Za-z0-9_-]{11}$/)
  expect(seen.has(key)).toBe(false)
  seen.add(key)
  for (const child of node.children ?? []) expectNodeKeys(child, seen)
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

async function edit(container: Page | Locator) {
  await button(header(container), '編集').click()
  await expect(titleField(container)).toBeEditable()
}

async function create(container: Page | Locator) {
  await button(header(container), '子ページ作成').click()
  await expect(form(container)).toHaveAccessibleName('子ページ作成')
  await expect(titleField(container)).toBeEditable()
}

async function view(container: Page | Locator, title: string) {
  await button(form(container), '閲覧に戻る').click()
  await expect(header(container).getByText(title, { exact: true })).toBeVisible()
  await expect(article(container, title)).toHaveAttribute('aria-busy', 'false')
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

async function splitLifeAndBook(page: Page) {
  await page.setViewportSize({ width: 1600, height: 900 })
  await entry(tree(page), life.title).click()
  await button(page, '新しいタブを開く').click()
  await entry(tree(page), book.title).click()
  const source = page.locator('#reader-tab-2')
  const target = page.locator('.reader-main:visible')
  const from = (await source.boundingBox())!
  const to = (await target.boundingBox())!
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
  await page.mouse.down()
  await page.mouse.move(to.x + to.width - 2, to.y + to.height / 2, { steps: 8 })
  await expect(page.locator('[data-reader-drop="right"]')).toBeVisible()
  await page.mouse.up()
  const left = page.locator('[data-reader-pane]').filter({ has: page.locator('#reader-tab-1') })
  const right = page.locator('[data-reader-pane]').filter({ has: source })
  await expect(page.getByRole('tabpanel')).toHaveCount(2)

  return { left, right }
}

test('Book と Page の子を発火元のペインに開き、親・階層・検索を更新する', async ({ page, library }) => {
  const { left, right } = await splitLifeAndBook(page)
  let parent = book
  let parentPath = owner + '/sousarc/' + book.id
  for (const [index, id] of ['field-notes', 'night-notes'].entries()) {
    const title = ['採集記録', '夜間観察'][index]
    const root = title + 'の本文見出し'
    const tabs = right.getByRole('tab')
    const parentTabId = await right.getByRole('tab', { selected: true }).getAttribute('id')
    await create(right)
    await expect(tabs).toHaveCount(index + 2)
    const childTabId = await right.getByRole('tab', { selected: true }).getAttribute('id')
    expect(parentTabId).toBeTruthy()
    expect(childTabId).toBeTruthy()
    expect(childTabId).not.toBe(parentTabId)
    await right.locator('#' + parentTabId).click()
    await expect(article(right, parent.title)).toBeVisible()
    await right.locator('#' + childTabId).click()
    await titleField(right).fill(title)
    await form(right).locator('summary').filter({ hasText: /^文書情報$/ }).click()
    await form(right).getByLabel('文書ID', { exact: true }).fill(id)
    await replaceText(bodyEditor(right).locator('h1'), root)
    const saved = await save(page, createPath, right)
    expect(saved).toMatchObject({ revision: '1', entry: { kind: 'page', parent: parent.key, id, title } })
    await expect(right.getByRole('tab', { selected: true })).toHaveAttribute('id', childTabId!)
    await view(right, title)
    parentPath += '/' + id
    await expect(header(right).getByRole('navigation')).toHaveText(parentPath)
    await expect(article(right, title).getByRole('heading', { level: 1 })).toHaveText(root)
    const parentBranch = entry(tree(page), parent.title).locator('..')
    // The parent and child must be immediate tree levels, including the grandchild on the second save.
    await expect(parentBranch.locator(':scope > ul > li > .reader-entry').filter({ hasText: id })).toHaveCount(1)
    await expect(article(left, life.title)).toBeVisible()
    await expect(left.getByRole('tab')).toHaveCount(1)
    parent = { key: saved.entry.key, title, id }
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
  const me = await page.request.get(library.url + '/api/v1/auth/me')
  const { entry: root } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  await library.seedEditorTags((await me.json()).key, root.workshop!, root.key, 'tree-order')
  await library.reindex(owner)
  await page.reload()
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
  await expect(grip('公開タグ')).toHaveCount(0)
  await expect(grip('スプライトの子育て')).toHaveCount(0)
  await move(() => grip('資料集').press('Alt+ArrowUp'))
  await expect(rootTitles.first()).toHaveText('資料集')
  await move(() => grip('索引タグ').press('Alt+ArrowUp'))
  await expect(rootTitles).toHaveText(['資料集', book.title, '索引タグ', '共有タグ', '公開タグ'])
  await move(() => grip('資料タグ').press('Alt+ArrowUp'))
  await expect(bookTitles).toHaveText([life.title, culture, '資料タグ', bookTag])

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

  await entry(nav, '共有タグ').click()
  const related = page.getByRole('region', { name: '関連文書' }).locator('.reader-link strong')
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
    await other.setViewportSize({ width: 390, height: 340 })
    await button(other.getByRole('contentinfo'), 'ナビゲーションを開く').click()
    // 指を動かせないままでも、ナビの端に保持すると下の行までたどれる。
    const scroller = other.locator('.reader-nav-body')
    const lifeGrip = tree(other).getByRole('button', { name: life.title + 'の並べ替え', exact: true })
    await lifeGrip.scrollIntoViewIfNeeded()
    const start = await scroller.evaluate(node => node.scrollTop)
    const handle = (await lifeGrip.boundingBox())!
    const area = (await scroller.boundingBox())!
    await other.mouse.move(handle.x + handle.width / 2, handle.y + handle.height / 2)
    await other.mouse.down()
    await other.mouse.move(area.x + area.width / 2, area.y + area.height - 5, { steps: 4 })
    await expect.poll(() => scroller.evaluate(node => node.scrollTop)).toBeGreaterThan(start)
    await other.keyboard.press('Escape')
    await other.mouse.up()
    await other.setViewportSize({ width: 390, height: 844 })
    await expect(grip(other)).toBeInViewport()
    const disclosure = button(tree(other), culture + 'を折りたたむ')
    await disclosure.click()
    await expect(tree(other).getByText(money.title, { exact: true })).toHaveCount(0)
    const from = (await grip(other).boundingBox())!
    const to = (await entry(tree(other), life.title).boundingBox())!
    let posts = 0
    other.on('request', r => { if (r.url().endsWith('/tree/reorder')) posts++ })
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
    for (const [window, status] of [[other, 204], [page, 409]] as const) {
      const [response] = await Promise.all([
        window.waitForResponse(r => r.url().endsWith('/tree/reorder')),
        grip(window).press('Alt+ArrowUp'),
      ])
      expect(response.status()).toBe(status)
      const children = entry(tree(window), book.title).locator('..').locator(':scope > ul > li > .reader-entry strong')
      await expect(children.first()).toHaveText(culture)
    }
    expect(posts).toBe(1)
    await expect(page.getByRole('alert')).toBeVisible()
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
      await entry(tree(page), original.title).click()
      const before = await snapshot(page, original.key)
      expect(before.revision).toBe('0')
      expectNodeKeys(before.body!['doc-root'], new Set())
      const heading = before.body!['doc-root'].heading.title
      await edit(page)
      await expect(titleField(page)).toHaveValue(original.title)
      await expect(bodyEditor(page).locator('h1')).toHaveText(heading)
      // Force an actual WYSIWYG round trip before saving the metadata change.
      await bodyEditor(page).locator('h1').click()
      await page.keyboard.press('End')
      await page.keyboard.insertText('追記')
      await page.keyboard.press('Control+z')
      await expect(bodyEditor(page).locator('h1')).toHaveText(heading)
      const title = '改訂 ' + original.title
      await titleField(page).fill(title)
      expect((await save(page, editPath(original.key))).revision).toBe('1')
      await view(page, title)
      await expect(page.getByRole('tab')).toHaveCount(1)
      await expect(entry(tree(page), title)).toHaveAttribute('aria-current', 'page')
      await expect(article(page, title).getByRole('heading', { level: 1 })).toHaveText(heading)
      expect((await snapshot(page, original.key)).body).toEqual(before.body)
      // Change just the root heading so the second write carries the entire keyed SSDF tree.
      await edit(page)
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
  const { left, right } = await splitLifeAndBook(page)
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
  await entry(tree(page), 'スプライトの設定').click()
  const related = left.getByRole('region', { name: '関連文書' })
  await expect(entry(related, updated)).toBeVisible()
  await edit(right)
  const finalTitle = '決定版スプライト設定'
  await titleField(right).fill(finalTitle)
  await save(page, editPath(book.key), right)
  await expect(entry(related, finalTitle)).toBeVisible()
  await expect(entry(related, updated)).toHaveCount(0)
  await view(right, finalTitle)
  await entry(related, finalTitle).click()
  await expect(header(left).getByText(finalTitle, { exact: true })).toBeVisible()
  expect(new URL(page.url()).origin).toBe(library.url)
})

async function addTags(page: Page, library: Harness) {
  const me = await page.request.get(library.url + '/api/v1/auth/me')
  expect(me.ok()).toBe(true)
  const { entry: root } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  await library.seedEditorTags((await me.json()).key, root.workshop!, root.key)
  await library.reindex(owner)
  await page.reload()
  await expect(header(page).getByRole('list', { name: '付与タグ' }).getByRole('button')).toHaveCount(3)
}

test('両スコープの Local Tag のタイトルと本文を保存し、付与タグと関連 Book をたどる', async ({ page, library }) => {
  await addTags(page, library)
  for (const [name, scope] of [['スプライトの設定', 'Book Local Tag'], ['共有タグ', 'WorkShop Local Tag']]) {
    await header(page).getByRole('list', { name: '付与タグ' }).getByRole('button', { name: name + ' ' + scope }).click()
    await expect(header(page).getByText(scope, { exact: true })).toBeVisible()
    const key = (await page.locator('.reader-main:visible').getAttribute('data-entry-key'))!
    expect((await snapshot(page, key)).body).toBeNull()
    await edit(page)
    const title = name + '改訂'
    await titleField(page).fill(title)
    await save(page, editPath(key))
    expect((await snapshot(page, key)).body).toBeNull()
    await button(form(page), '本文を追加').click()
    await replaceText(bodyEditor(page).locator('h1'), 'タグの見出し')
    await replaceText(bodyEditor(page).locator('p'), 'タグ本文 ' + name)
    expect((await save(page, editPath(key))).revision).toBe('2')
    await view(page, title)
    await expect(article(page, title).getByText('タグ本文 ' + name, { exact: true })).toBeVisible()
    await button(page.getByRole('navigation', { name: '文書ナビゲーション' }), 'Tags').click()
    await expect(entry(page.getByRole('list', { name: 'タグ一覧' }), title)).toBeVisible()
    await entry(page.getByRole('region', { name: '関連文書' }), book.title).click()
    await expect(header(page).getByRole('list', { name: '付与タグ' }).getByRole('button', { name: title + ' ' + scope })).toBeVisible()
  }
  await entry(await search(page, '共有タグ改訂'), '共有タグ改訂').click()
  await expect(article(page, '共有タグ改訂')).toBeVisible()
})

async function postDocument(page: Page, path: string, kind: 'create' | 'update', value: object) {
  const body = Array.from((await wire()).encode_write(kind, value))
  return page.evaluate(async ({ path, body }) => (await fetch(path, {
    method: 'POST', credentials: 'same-origin',
    headers: { 'Content-Type': 'application/msgpack', 'X-SousARC-CSRF': '1' },
    body: new Uint8Array(body),
  })).status, { path, body })
}

test('Global Tag と別所有者の文書を権威サーバーで保護する', async ({ page, browser, library }) => {
  await addTags(page, library)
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

test('再読み込み・作成キャンセル・タブを閉じた後の下書き復元と、ログアウト後の消去', async ({ page, library }) => {
  const posts: string[] = []
  page.on('request', req => {
    const path = new URL(req.url()).pathname
    if (req.method() === 'POST' && (path === createPath || path.endsWith('/edit'))) posts.push(path)
  })
  await create(page)
  const title = '未作成の観察ノート'
  await titleField(page).fill(title)
  await replaceText(bodyEditor(page).locator('p'), '未確定の観察本文')
  await stored(page)
  await page.reload()
  await expect(titleField(page)).toHaveValue(title)
  await expect(bodyEditor(page).locator('p')).toHaveText('未確定の観察本文')
  await button(form(page), 'キャンセル').click()
  await expect(article(page, book.title)).toBeVisible()
  await expect(entry(tree(page), title)).toHaveCount(0)
  await create(page)
  await restoreCandidate(page)
  await expect(titleField(page)).toHaveValue(title)
  await expect(bodyEditor(page).locator('p')).toHaveText('未確定の観察本文')
  await button(form(page), 'キャンセル').click()

  await entry(tree(page), life.title).click()
  await edit(page)
  await titleField(page).fill('閉じたタブの草稿')
  await stored(page)
  await page.getByRole('tab', { selected: true }).press('Delete')
  await expect(form(page)).toHaveCount(0)
  await entry(tree(page), life.title).click()
  await edit(page)
  await restoreCandidate(page)
  await expect(titleField(page)).toHaveValue('閉じたタブの草稿')
  await stored(page)
  await view(page, life.title)

  const closing = await page.context().newPage()
  await closing.goto(library.url)
  await edit(closing)
  await titleField(closing).fill('閉じたブラウザタブの書名')
  await stored(closing)
  await closing.close()
  await entry(tree(page), book.title).click()
  await edit(page)
  await restoreCandidate(page)
  await expect(titleField(page)).toHaveValue('閉じたブラウザタブの書名')
  const second = await page.context().newPage()
  await second.goto(library.url)
  expect(await draftCount(second)).toBeGreaterThan(0)
  await button(second, 'ログアウト').click()
  await expect(account(page).getByRole('heading', { name: 'ログイン' })).toBeVisible()
  await expect.poll(() => draftCount(page)).toBe(0)
  await account(page).getByLabel('利用者 ID').fill(owner)
  await button(account(page), 'ログイン').click()
  await expect(tree(page)).toBeVisible()
  await entry(tree(page), life.title).click()
  await edit(page)
  await expect(titleField(page)).toHaveValue(life.title)
  await expect(form(page)).not.toContainText('この端末の別の下書き')
  await view(page, life.title)
  await entry(tree(page), book.title).click()
  await create(page)
  await expect(titleField(page)).toHaveValue('')
  await expect(form(page)).not.toContainText('この端末の別の下書き')
  expect(posts).toEqual([])
})

test('同一利用者の別ブラウザタブで競合した変更を確認し、最新版に適用する', async ({ page, library }) => {
  const second = await page.context().newPage()
  await second.goto(library.url)
  await edit(page)
  await edit(second)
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
  await expect(titleField(second)).toHaveValue(title)
  expect((await save(second, editPath(book.key))).revision).toBe('2')
  await view(second, title)
  await expect(article(second, title).getByRole('heading', { level: 1 })).toHaveText(localH1)
  await view(page, title)
  await page.reload()
  await expect(article(page, title).getByRole('heading', { level: 1 })).toHaveText(localH1)
})

test('作成応答の喪失後に同じ要求を再送し、応答待ちの追記を次版に保存する', async ({ page, library }) => {
  await create(page)
  const title = '再送する子ページ'
  await titleField(page).fill(title)
  const first = Promise.withResolvers<{ bytes: Buffer; receipt: SaveReceipt }>()
  await page.route(library.url + createPath, async route => {
    try {
      const committed = await route.fetch()
      expect(committed.ok()).toBe(true)
      const receipt = (await wire()).decode('saveReceipt', await committed.body()) as SaveReceipt
      first.resolve({ bytes: route.request().postDataBuffer()!, receipt })
      await route.abort('connectionreset')
    } catch (error) {
      first.reject(error)
      throw error
    }
  }, { times: 1 })
  await button(form(page), '保存').click()
  const { bytes, receipt } = await first.promise
  expect(receipt).toMatchObject({ revision: '1', entry: { title, parent: book.key } })
  await expect(button(form(page), '保存を再試行')).toBeEnabled()
  await page.reload()
  await expect(titleField(page)).toHaveValue(title)
  const committed = Promise.withResolvers<void>()
  const deliver = Promise.withResolvers<void>()
  await page.route(library.url + createPath, async route => {
    try {
      expect(route.request().postDataBuffer()).toEqual(bytes)
      const response = await route.fetch()
      expect(response.ok()).toBe(true)
      expect((await wire()).decode('saveReceipt', await response.body())).toEqual(receipt)
      committed.resolve()
      await deliver.promise
      await route.fulfill({ response })
    } catch (error) {
      committed.reject(error)
      throw error
    }
  }, { times: 1 })
  await button(form(page), '保存を再試行').click()
  const later = '応答待ちに書いた本文'
  try {
    await committed.promise
    await replaceText(bodyEditor(page).locator('p'), later)
    await titleField(page).fill('追記後の書名')
  } finally {
    deliver.resolve()
  }
  await expect(form(page)).toHaveAccessibleName('文書の編集')
  await expect(titleField(page)).toHaveValue('追記後の書名')
  await expect(bodyEditor(page).locator('p')).toHaveText(later)
  const before = await snapshot(page, receipt.entry.key)
  expect(before.revision).toBe('1')
  expect(before.entry.title).toBe(title)
  expect(JSON.stringify(before.body)).not.toContain(later)
  await expect(entry(tree(page), title)).toHaveCount(1)
  expect((await save(page, editPath(receipt.entry.key))).revision).toBe('2')
  await view(page, '追記後の書名')
  await expect(article(page, '追記後の書名')).toContainText(later)
  await expect(entry(tree(page), title)).toHaveCount(0)
  const catalog = await read(page, '/api/v1/workshops/' + receipt.entry.workshop + '/tree', 'tree')
  expect(catalog.entries.filter(e => e.parent === book.key && (e.title === title || e.title === '追記後の書名')))
    .toEqual([{ ...receipt.entry, title: '追記後の書名' }])
})

test('1024×640 と狭幅で日本語 IME・書式・表・リンクを編集し、保存した本文を閲覧する', async ({ page, library }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  await create(page)
  const editor = form(page)
  const body = bodyEditor(page)
  const toolbar = editor.getByRole('toolbar', { name: '本文の書式' })
  const title = 'フィールド手帳'
  await titleField(page).fill(title)
  await expect(titleField(page)).toBeInViewport()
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
  await selectContents(first)
  await button(toolbar, '太字').click()
  await expect(first.locator('strong')).toHaveText('生態観察')
  await button(toolbar, '傍点').click()
  await expect(first.locator('em')).toHaveText('生態観察')

  const external = 'https://example.test/field-notes'
  const internal = 'sarcdoc:' + money.key + '#' + money.anchor
  for (const [kind, label, href] of [['外部リンク', '観察資料', external], ['内部リンク', '交換札の節へ', internal]]) {
    await button(toolbar, '段落').click()
    await page.keyboard.insertText(label)
    const paragraph = body.locator('p').filter({ hasText: label })
    await selectContents(paragraph)
    await button(toolbar, kind).click()
    const dialog = editor.getByRole('group', { name: 'リンクの編集' })
    await dialog.getByLabel(kind + '先').fill(href)
    await button(dialog, 'リンクを適用').click()
    await expect(paragraph.getByRole('link')).toHaveAttribute('href', href)
  }
  await button(toolbar, '表を挿入').click()
  const table = body.getByRole('table')
  const rows = table.getByRole('row')
  const controls = editor.getByRole('group', { name: '表の編集' })
  await rows.first().getByRole('cell').first().click()
  const initialRows = await rows.count()
  const initialColumns = await rows.first().getByRole('cell').count()
  await button(controls, '行を追加').click()
  await expect(rows).toHaveCount(initialRows + 1)
  await button(controls, '列を追加').click()
  await expect(rows.first().getByRole('cell')).toHaveCount(initialColumns + 1)
  await rows.first().getByRole('cell').first().click()
  await button(controls, '行のヘッダー').click()
  await replaceText(rows.first().locator('th').first(), '季節')
  await button(controls, '表題を編集').click()
  await replaceText(table.locator('caption'), '観察表')

  await page.setViewportSize({ width: 390, height: 640 })
  await expect(button(editor, '保存')).toBeInViewport()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  const cell = rows.last().getByRole('cell').last()
  await replaceText(cell, '秋')
  const receipt = await save(page, createPath)
  await view(page, title)
  const reader = article(page, title)
  await expect(reader.locator('strong')).toHaveText('生態観察')
  await expect(reader.locator('em')).toHaveText('生態観察')
  const savedTable = reader.getByRole('table', { name: '観察表' })
  await expect(savedTable.getByRole('row')).toHaveCount(initialRows + 1)
  await expect(savedTable.getByRole('columnheader')).toHaveCount(initialColumns + 1)
  await expect(savedTable.getByRole('columnheader', { name: '季節' })).toBeVisible()
  await expect(savedTable.getByRole('cell', { name: '秋' })).toBeVisible()
  await expect(reader.getByRole('link', { name: '観察資料' })).toHaveAttribute('href', external)
  expect((await snapshot(page, receipt.entry.key)).body?.schema_version).toBe(2)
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

test('Markdown の色と空白を閲覧まで保持し、コード境界を越えて同じ履歴を操作する', async ({ page, library }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  await create(page)
  const title = 'Markdown 観察記録'
  await titleField(page).fill(title)
  const body = bodyEditor(page)
  const toolbar = form(page).getByRole('toolbar', { name: '本文の書式' })
  const paragraphs = body.locator('section > p')
  await replaceText(paragraphs.first(), '前の段落')
  await button(toolbar, '段落').click()
  await page.keyboard.insertText('後の段落')
  await paragraphs.first().click()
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

  const saved = await save(page, createPath)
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
