import { expect, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import type { MovePage, MovePageReceipt, SaveReceipt } from '../../src/reader/types.ts'
import selectionFixture from '../fixtures/tree-selection.json' with { type: 'json' }
import {
  article, book, createPath, documentTab, edit, entry, header, life, money, owner, postDocument,
  read, seedTags, snapshot, readerTabList, test, titleField, tree, watchMoveFeedback, wire,
} from './editor-library.ts'

const culture = 'スプライトの文化'
const childcare = 'スプライトの子育て'
const education = 'スプライトの教育'
const technology = 'スプライトの技術'
const reference = '資料集'
const bookTag = '資料タグ'
const baseBookTag = 'スプライトの設定'
const grip = (page: Page, title: string) => tree(page).getByRole('button', { name: title + 'の並べ替え', exact: true })
const row = (page: Page, title: string) => entry(tree(page), title)
const children = (page: Page, title: string) => row(page, title).locator('..').locator(':scope > ul > li > .reader-entry strong')
const movePath = '/tree/move-page'
const reorderPath = '/tree/reorder'
const groupMovePath = '/tree/move-entries'
const treePost = (url: string) => [movePath, reorderPath, groupMovePath].some(path => url.endsWith(path))

test.use({ trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1440, height: 1200 } })

async function drop(page: Page, from: string, onto: string, placement: MovePage['placement'], valid = true, beforeTag?: string) {
  const handle = grip(page, from)
  const target = row(page, onto)
  await expect(handle).toBeEnabled()
  await expect(handle).toBeInViewport()
  await expect(target).toBeInViewport()
  const sourceBox = (await handle.boundingBox())!
  const targetBox = (await target.boundingBox())!
  const y = placement === 'before' ? 2 : placement === 'after' ? targetBox.height - 2 : targetBox.height / 2
  await page.mouse.move(sourceBox.x + sourceBox.width / 2, sourceBox.y + sourceBox.height / 2)
  await page.mouse.down()
  try {
    await page.mouse.move(targetBox.x + targetBox.width / 2, targetBox.y + y, { steps: 8 })
    const hint = tree(page).locator('[data-reorder-placement]')
    if (beforeTag) await expect(row(page, beforeTag).locator('..')).toHaveAttribute('data-reorder-placement', 'before')
    else if (valid) await expect(hint).toHaveAttribute('data-reorder-placement', placement)
    else await expect(hint).toHaveCount(0)
  } finally {
    await page.mouse.up()
  }
}

async function dropResponse(page: Page, from: string, onto: string, placement: MovePage['placement'], beforeTag?: string) {
  const [response] = await Promise.all([
    page.waitForResponse(r => r.request().method() === 'POST' && treePost(r.url()), { timeout: 10_000 }),
    drop(page, from, onto, placement, true, beforeTag),
  ])
  return response
}

async function movePage(page: Page, from: string, onto: string, placement: MovePage['placement']) {
  const response = await dropResponse(page, from, onto, placement)
  expect(response.url()).toContain(movePath)
  expect(response.status()).toBe(200)
  expect(response.headers()['content-type']).toContain('application/msgpack')
  return (await wire()).decode('movePageReceipt', await response.body()) as MovePageReceipt
}

function captureNotices(page: Page) {
  return page.evaluateHandle(() => {
    const details: unknown[] = []
    window.addEventListener('sousarc-tree-move-notice', event => details.push((event as CustomEvent).detail))
    return details
  })
}

type FixturePage = { page: string; children: FixturePage[] }
const fixtureRoot = '一括移動の試験用Page'

async function seedSelectionTree(page: Page, pages: FixturePage[]) {
  const body = (await snapshot(page, money.key)).body!
  const path = new URL(createPath, page.url())
  const bindings = await wire()
  async function create(parent_key: string, title: string) {
    const value = { parent_key, title, body, request_id: randomUUID(), id: null }
    const response = await page.request.post(path.href, {
      data: Buffer.from(bindings.encode_write('create', value)),
      headers: { Origin: path.origin, 'Content-Type': 'application/msgpack', 'X-SousARC-CSRF': '1' },
    })
    expect(response.status(), title).toBe(200)
    return (bindings.decode('saveReceipt', await response.body()) as SaveReceipt).entry.key
  }
  async function seedChildren(parent: string, nodes: FixturePage[]) {
    for (const node of nodes) {
      const key = await create(parent, node.page)
      await seedChildren(key, node.children)
    }
  }
  await seedChildren(await create(book.key, fixtureRoot), pages)
  await page.reload()
  await expect(row(page, fixtureRoot)).toBeVisible()
}

async function expectTree(page: Page, parent: string, nodes: FixturePage[]) {
  await expect(children(page, parent)).toHaveText(nodes.map(node => node.page))
  for (const node of nodes) await expectTree(page, node.page, node.children)
}

for (const scenario of selectionFixture.scenarios) {
  test(`一括移動 ${scenario.description}`, async ({ page, library: _library }) => {
    await page.setViewportSize({ width: 1440, height: 1500 })
    await seedSelectionTree(page, scenario.initialTree)
    await expectTree(page, fixtureRoot, scenario.initialTree)
    for (const step of scenario.selectionActions) {
      const modifiers = step.modifier === 'Ctrl' ? ['ControlOrMeta'] as const
        : step.modifier === 'Shift' ? ['Shift'] as const : []
      await row(page, step.page).click({ modifiers: [...modifiers] })
    }
    for (const title of scenario.explicitSelection) await expect(row(page, title)).toHaveAttribute('aria-pressed', 'true')
    const ancestorCase = scenario.id === 'ancestor-and-child'
    if (ancestorCase) {
      await expect(row(page, 'C')).toHaveAttribute('aria-pressed', 'true')
      await tree(page).getByRole('button', { name: 'Aを折りたたむ', exact: true }).click()
      await expect(row(page, 'C')).toHaveCount(0)
    }
    const response = await dropResponse(page, scenario.drop.dragPage, scenario.drop.targetPage, 'before')
    expect(response.status()).toBe(200)
    expect(response.url()).toContain(ancestorCase ? movePath : groupMovePath)
    if (ancestorCase) await tree(page).getByRole('button', { name: 'Aを展開する', exact: true }).click()
    await expectTree(page, fixtureRoot, scenario.expectedTree)
    await page.reload()
    await expectTree(page, fixtureRoot, scenario.expectedTree)
    await expect(article(page, book.title)).toBeVisible()
  })
}

test('複数選択をノブのAltキー操作でまとめて並べ替える', async ({ page, library: _library }) => {
  const scenario = selectionFixture.scenarios[0]
  await seedSelectionTree(page, scenario.initialTree)
  await row(page, 'B').click()
  await row(page, 'C').click({ modifiers: ['Shift'] })
  const [response] = await Promise.all([
    page.waitForResponse(r => r.url().endsWith(groupMovePath)),
    grip(page, 'C').press('Alt+ArrowDown'),
  ])
  expect(response.status()).toBe(200)
  await expectTree(page, fixtureRoot, scenario.expectedTree)
  await expect(grip(page, 'C')).toBeFocused()
})

test('別々の親から別Bookへ集め、戻すときにIDが衝突するとどの枝も移動しない', async ({ page, library }) => {
  const catalog = await seedTags(page, library, 'tree-order')
  const cultureKey = catalog.entries.find(candidate => candidate.title === culture)!.key
  const tagKey = catalog.entries.find(candidate => candidate.title === bookTag)!.key
  const original = await snapshot(page, money.key)
  const notices = await captureNotices(page)

  async function selectBranches() {
    await row(page, culture).click()
    await row(page, childcare).click({ modifiers: ['ControlOrMeta'] })
  }
  await selectBranches()
  const moved = await dropResponse(page, culture, reference, 'last')
  expect(moved.url()).toContain(groupMovePath)
  expect(moved.status()).toBe(200)
  const suspended = [{ page_key: cultureKey, tag_key: tagKey }, { page_key: money.key, tag_key: tagKey }]
  expect((await wire()).decode('movePageReceipt', await moved.body())).toEqual({
    suspended_tags: expect.arrayContaining(suspended),
  })
  await expect.poll(() => notices.jsonValue()).toMatchObject([
    { type: 'tags-suspended', suspended_tags: expect.arrayContaining(suspended) },
  ])
  await expect(children(page, reference)).toHaveText([childcare, culture])
  await expect(children(page, culture)).toHaveText([education, technology, money.title])
  await expect(children(page, life.title)).toHaveCount(0)

  expect(await postDocument(page, createPath, 'create', {
    request_id: randomUUID(), parent_key: book.key, id: original.entry.id,
    title: '移動先の同じID', body: original.body,
  })).toBe(200)
  // 競合判定が古い順序の版で先に止まらないよう、作成を反映させる。
  await page.reload()
  const conflictNotices = await captureNotices(page)
  await selectBranches()
  const refused = await dropResponse(page, culture, book.title, 'last')
  expect(refused.url()).toContain(groupMovePath)
  expect(refused.status()).toBe(409)
  const conflicts = [{ id: original.entry.id }]
  expect((await wire()).decode('movePageConflict', await refused.body())).toEqual({ conflicts })
  await expect.poll(() => conflictNotices.jsonValue()).toMatchObject([{ type: 'id-conflict', conflicts }])
  await page.reload()
  await expect(children(page, reference)).toHaveText([childcare, culture])
  await expect(children(page, culture)).toHaveText([education, technology, money.title])
  await expect(children(page, life.title)).toHaveCount(0)
})

test('文書ツリーとタグ一覧で選択と閲覧を分け、編集中の下書きを保つ', async ({ page, library: _library }) => {
  await edit(page)
  await titleField(page).fill('未保存の設定メモ')
  const active = readerTabList(page).getByRole('tab', { selected: true })
  const editTab = await active.getAttribute('id')
  const url = page.url()

  await row(page, culture).click()
  await expect(row(page, culture)).toHaveAttribute('aria-pressed', 'true')
  await expect(row(page, money.title)).toHaveAttribute('aria-pressed', 'true')
  await row(page, technology).press('Control+Space')
  await row(page, culture).click({ modifiers: ['ControlOrMeta'] })
  await expect(row(page, culture)).not.toHaveAttribute('aria-pressed', 'true')
  await expect(row(page, education)).not.toHaveAttribute('aria-pressed', 'true')
  await expect(row(page, technology)).toHaveAttribute('aria-pressed', 'true')
  await expect(row(page, book.title)).toHaveAttribute('aria-current', 'page')

  const nav = page.getByRole('navigation', { name: '文書ナビゲーション' })
  await nav.getByRole('button', { name: 'Tags', exact: true }).click()
  const tag = entry(nav.getByRole('list', { name: 'タグ一覧' }), baseBookTag)
  await expect(tag).toHaveAccessibleDescription(/Spaceで選択します。.*Enterを押すと開きます。/)
  await tag.press('Space')
  await expect(tag).toHaveAttribute('aria-pressed', 'true')
  await expect(active).toHaveAttribute('id', editTab!)
  await expect(page).toHaveURL(url)
  await expect(titleField(page)).toHaveValue('未保存の設定メモ')
  await tag.press('Enter')
  await expect(tag).toHaveAttribute('aria-current', 'page')
  await expect(active).not.toHaveAttribute('id', editTab!)
  await expect(page.getByRole('region', { name: '関連文書', exact: true })).toBeVisible()

  await nav.getByRole('button', { name: 'WorkShop', exact: true }).click()
  await expect(row(page, technology)).toHaveAttribute('aria-pressed', 'true')
  await row(page, life.title).dblclick()
  await expect(row(page, life.title)).toHaveAttribute('aria-current', 'page')
  await page.locator('#' + editTab).click()
  await expect(titleField(page)).toHaveValue('未保存の設定メモ')
})

test.describe('タッチ入力', () => {
  test.use({ hasTouch: true })
  test('行を1回タップすると選択し、2回目でナビから本文を開く', async ({ page, library: _library }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.getByRole('contentinfo').getByRole('button', { name: 'ナビゲーションを開く' }).tap()
    const target = row(page, life.title)
    await target.tap()
    await expect(target).toHaveAttribute('aria-pressed', 'true')
    await expect(row(page, book.title)).toHaveAttribute('aria-current', 'page')
    await target.tap()
    await expect(tree(page)).toBeHidden()
    await expect(article(page, life.title)).toBeVisible()
  })
})

test('子孫や自身へのドロップを拒否し、子への追加と行端への移動でも選択中の子孫の下書きを保つ', async ({ page, library: _library }) => {
  await expect(grip(page, book.title)).toBeVisible()
  await expect(grip(page, baseBookTag)).toBeVisible()
  await expect(grip(page, childcare)).toBeEnabled()
  await row(page, money.title).dblclick()
  await edit(page)
  const draft = '移動中の通貨メモ'
  await titleField(page).fill(draft)
  const selected = readerTabList(page).getByRole('tab', { selected: true })
  const tabId = await selected.getAttribute('id')
  expect(tabId).toBeTruthy()

  const posts: string[] = []
  page.on('request', req => {
    if (req.method() === 'POST' && treePost(req.url())) posts.push(new URL(req.url()).pathname)
  })
  await drop(page, culture, culture, 'last', false)
  await drop(page, culture, money.title, 'last', false)
  await drop(page, culture, money.title, 'before', false)
  await drop(page, culture, baseBookTag, 'last', false)

  // The only child in Life can receive an entire subtree as its first child.
  expect(await movePage(page, culture, childcare, 'last')).toEqual({ suspended_tags: [] })
  await expect(children(page, childcare)).toHaveText([culture])
  await expect(children(page, culture)).toHaveText([education, technology, money.title])
  await expect(children(page, book.title)).toHaveText([life.title, baseBookTag])
  await expect(row(page, money.title)).toHaveAttribute('aria-current', 'page')
  await expect(selected).toHaveAttribute('id', tabId!)
  await expect(titleField(page)).toHaveValue(draft)
  await drop(page, life.title, money.title, 'last', false)

  // Edge on another parent's child reparents the branch. The next edge is between siblings.
  await movePage(page, culture, life.title, 'before')
  await expect(children(page, book.title)).toHaveText([culture, life.title, baseBookTag])
  const reorder = await dropResponse(page, culture, life.title, 'after')
  expect(reorder.url()).toContain(reorderPath)
  expect(reorder.status()).toBe(204)
  await expect(children(page, book.title)).toHaveText([life.title, culture, baseBookTag])
  await movePage(page, money.title, childcare, 'after')
  await expect(children(page, life.title)).toHaveText([childcare, money.title])
  await movePage(page, life.title, book.title, 'last')
  await expect(children(page, book.title)).toHaveText([culture, life.title, baseBookTag])
  expect(posts.map(path => path.slice(path.lastIndexOf('/tree/')))).toEqual([movePath, movePath, reorderPath, movePath, movePath])
  await expect(row(page, money.title)).toHaveAttribute('aria-current', 'page')
  await expect(titleField(page)).toHaveValue(draft)
  expect((await snapshot(page, money.key)).entry.title).toBe(money.title)
})

test('別Bookの末尾に枝を移し、子孫のアドレス・付与タグ・関連文書を更新する', async ({ page, library }) => {
  const catalog = await seedTags(page, library, 'tree-order')
  const cultureKey = catalog.entries.find(e => e.title === culture)!.key
  const tagKey = catalog.entries.find(e => e.title === bookTag)!.key
  const address = header(page).getByRole('navigation', { name: '文書の階層 ID' })
  const tags = header(page).getByRole('list', { name: '付与タグ' })
  const oldPath = owner + '/sousarc/' + book.id + '/sprites-culture/sprites-money'
  const newPath = owner + '/sousarc/reference/sprites-culture/sprites-money'
  const addressPath = (path: string) => '/api/v1/document-header?path=' + encodeURIComponent(path)

  const link = new URL(library.url)
  link.searchParams.set('read', oldPath)
  await page.goto(link.href)
  await expect(address).toHaveText(oldPath)
  await expect(page).toHaveURL(link.href)
  const notices = await captureNotices(page)
  await expect(tags.getByRole('button', { name: bookTag + ' Book Local Tag' })).toBeVisible()
  expect(await movePage(page, childcare, reference, 'last')).toEqual({ suspended_tags: [] })
  await expect(children(page, reference)).toHaveText([childcare])
  await tree(page).getByRole('button', { name: reference + 'を折りたたむ', exact: true }).click()
  await expect(row(page, childcare)).toHaveCount(0)
  const receipt = await movePage(page, culture, reference, 'last')
  const suspended = [
    { page_key: cultureKey, tag_key: tagKey },
    { page_key: money.key, tag_key: tagKey },
  ]
  expect(receipt.suspended_tags).toHaveLength(2)
  expect(receipt.suspended_tags).toEqual(expect.arrayContaining(suspended))
  await expect.poll(() => notices.jsonValue()).toMatchObject([
    { type: 'tags-suspended', suspended_tags: expect.arrayContaining(suspended) },
  ])

  await expect(children(page, reference)).toHaveText([childcare, culture])
  await expect(children(page, culture)).toHaveText([education, technology, money.title])
  await expect(row(page, money.title)).toHaveAttribute('aria-current', 'page')
  await expect(address).toHaveText(newPath)
  await expect(page).toHaveURL(url => url.searchParams.get('read') === newPath)
  await expect(page.locator('.reader-main:visible')).toHaveAttribute('data-entry-key', money.key)
  await expect(tags.getByRole('button')).toHaveCount(1)
  await expect(tags.getByRole('button', { name: '公開タグ Global Tag' })).toBeVisible()
  expect((await page.request.get(library.url + addressPath(oldPath))).status()).toBe(404)
  expect((await read(page, addressPath(newPath), 'documentHeader')).entry.key).toBe(money.key)
  await address.getByRole('button', { name: 'sprites-culture' }).click()
  await expect(row(page, culture)).toHaveAttribute('aria-current', 'page')
  await expect(tags.getByRole('button', { name: '共有タグ WorkShop Local Tag' })).toBeVisible()
  await expect(tags.getByRole('button')).toHaveCount(1)

  await row(page, bookTag).dblclick()
  const related = page.getByRole('region', { name: '関連文書', exact: true }).locator('[data-collection-open]')
  await expect(related).toHaveText([book.title])
  expect(await movePage(page, culture, book.title, 'last')).toEqual({ suspended_tags: [] })
  await expect(related).toHaveText([book.title, culture, money.title])
  await related.filter({ hasText: money.title }).click()
  await expect(address).toHaveText(oldPath)
  await expect(tags.getByRole('button', { name: bookTag + ' Book Local Tag' })).toBeVisible()
})

test('Page・BookとLocal Tagを重ねると両者の境目に移動し、順番を保存する', async ({ page, library }) => {
  await seedTags(page, library, 'tree-order')
  const roots = tree(page).locator(':scope > li > .reader-entry strong')
  const bookChildren = children(page, book.title)
  const workshopTag = '共有タグ'
  const indexTag = '索引タグ'

  const moved = await dropResponse(page, childcare, bookTag, 'last', baseBookTag)
  expect(moved.url()).toContain(movePath)
  expect(moved.status()).toBe(200)
  await expect(bookChildren).toHaveText([life.title, culture, childcare, baseBookTag, bookTag])

  const tagMoved = await dropResponse(page, bookTag, money.title, 'last', baseBookTag)
  expect(tagMoved.url()).toContain(reorderPath)
  expect(tagMoved.status()).toBe(204)
  await expect(bookChildren).toHaveText([life.title, culture, childcare, bookTag, baseBookTag])

  const bookMoved = await dropResponse(page, book.title, indexTag, 'last', workshopTag)
  expect(bookMoved.url()).toContain(reorderPath)
  expect(bookMoved.status()).toBe(204)
  await expect(roots).toHaveText([reference, book.title, workshopTag, indexTag, '公開タグ'])

  const indexMoved = await dropResponse(page, indexTag, reference, 'last', workshopTag)
  expect(indexMoved.url()).toContain(reorderPath)
  expect(indexMoved.status()).toBe(204)
  await expect(roots).toHaveText([reference, book.title, indexTag, workshopTag, '公開タグ'])
  await page.reload()
  await expect(roots).toHaveText([reference, book.title, indexTag, workshopTag, '公開タグ'])
  await expect(bookChildren).toHaveText([life.title, culture, childcare, bookTag, baseBookTag])
})

test('移動先Bookで子孫のIDが競合すると枝をそのまま保ち、競合IDをイベントで知らせる', async ({ page, library }) => {
  const catalog = await seedTags(page, library, 'tree-order')
  const destination = catalog.entries.find(e => e.title === reference)!
  const duplicate = '既存の通貨メモ'
  const original = await snapshot(page, money.key)
  const status = await postDocument(page, createPath, 'create', {
    request_id: randomUUID(), parent_key: destination.key, id: original.entry.id, title: duplicate, body: original.body,
  })
  expect(status).toBe(200)
  // Reload so both parent revisions are current and the 409 can only be the duplicate ID.
  await page.reload()
  await expect(children(page, reference)).toHaveText([duplicate])
  await row(page, money.title).dblclick()
  const notices = await captureNotices(page)
  const { diagnostics, dialogs } = watchMoveFeedback(page)
  const conflict = await dropResponse(page, culture, reference, 'last')
  expect(conflict.url()).toContain(movePath)
  expect(conflict.status()).toBe(409)
  expect(conflict.headers()['content-type']).toContain('application/msgpack')
  const conflicts = [{ id: original.entry.id }]
  expect((await wire()).decode('movePageConflict', await conflict.body())).toEqual({ conflicts })
  await expect.poll(() => notices.jsonValue()).toMatchObject([{ type: 'id-conflict', conflicts }])
  expect(diagnostics).toEqual([])
  expect(dialogs()).toBe(0)
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(children(page, reference)).toHaveText([duplicate])
  await expect(children(page, book.title)).toContainText([culture])
  await expect(row(page, money.title)).toHaveAttribute('aria-current', 'page')
  await expect(header(page).getByRole('navigation')).toContainText(book.id + '/sprites-culture/sprites-money')
  expect(await snapshot(page, money.key)).toEqual(original)
})

test('空の409・404・通信失敗と移動後の再取得失敗をコンソールに記録し、下書きを保つ', async ({ page, library }) => {
  await row(page, money.title).dblclick()
  await edit(page)
  const draft = '未保存の通貨原稿'
  await titleField(page).fill(draft)
  const { diagnostics, dialogs } = watchMoveFeedback(page)
  const notices = await captureNotices(page)

  // Another reader changes the source group's revision behind the open editor.
  const other = await page.context().newPage()
  try {
    await other.goto(library.url)
    const [reordered] = await Promise.all([
      other.waitForResponse(r => r.url().endsWith(reorderPath)),
      grip(other, culture).press('Alt+ArrowUp'),
    ])
    expect(reordered.status()).toBe(204)
    await expect(children(other, book.title).first()).toHaveText(culture)
  } finally {
    await other.close()
  }
  await expect(children(page, book.title).first()).toHaveText(life.title)
  const stale = await dropResponse(page, culture, childcare, 'last')
  expect(stale.url()).toContain(movePath)
  expect(stale.status()).toBe(409)
  expect(await stale.body()).toHaveLength(0)
  await expect.poll(() => diagnostics.at(-1)).toBe('tree.move.denied')
  await expect(children(page, book.title).first()).toHaveText(culture)
  await expect(grip(page, culture)).toBeEnabled()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(titleField(page)).toHaveValue(draft)

  for (const failure of [404, 'network'] as const) {
    const before = diagnostics.length
    await page.route('**/tree/move-page', route => failure === 'network'
      ? route.abort('failed') : route.fulfill({ status: failure, body: '' }), { times: 1 })
    await drop(page, culture, childcare, 'last')
    await expect.poll(() => diagnostics.length).toBeGreaterThan(before)
    expect(diagnostics.at(-1)).toBe(failure === 'network' ? 'tree.move.unknown' : 'tree.move.denied')
    await expect(grip(page, culture)).toBeEnabled()
    await expect(page.getByRole('alert')).toHaveCount(0)
    await expect(children(page, book.title)).toContainText([culture])
    await expect(titleField(page)).toHaveValue(draft)
  }

  // Let the write commit, then lose only the tree refresh. The editor must stay mounted.
  const before = diagnostics.length
  await page.route(url => /\/workshops\/[^/]+\/tree$/.test(url.pathname),
    route => route.abort('failed'), { times: 1 })
  expect(await movePage(page, culture, childcare, 'last')).toEqual({ suspended_tags: [] })
  await expect.poll(() => diagnostics.length).toBeGreaterThan(before)
  expect(diagnostics.at(-1)).toBe('tree.refresh.failure')
  await expect(grip(page, culture)).toBeEnabled()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(titleField(page)).toHaveValue(draft)
  expect(await notices.jsonValue()).toEqual([])
  expect(diagnostics).not.toContain('unexpected')
  expect(dialogs()).toBe(0)
  await page.reload()
  await expect(children(page, childcare)).toHaveText([culture])
  await documentTab(page).click()
  await expect(titleField(page)).toHaveValue(draft)
})
