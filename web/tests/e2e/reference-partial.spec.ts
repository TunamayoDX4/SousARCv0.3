import { expression } from './formula-helpers.ts'
import { expect, type Page } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { article, book, edit, editPath, entry, form, life, money, readerTabList, snapshot, test, tree, wire } from './editor-library.ts'
import { exportId, nodeKey, replaceBody, seedDirectInputs, seedLinkedInputs } from './reference-library.ts'
import type { BlockNode, EditableBody } from '../../src/reader/types.ts'
import type { UsagePage, HealthPage } from '../../src/references/inspection.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1160, height: 920 } })

const reader = (page: Page) => article(page, money.title)
const open = (page: Page) => entry(tree(page), money.title).dblclick()
const ref = (page: Page, key: string) => reader(page).locator(`[data-anchor="${key}"]`)

async function inspect<T>(page: Page, kind: 'usages' | 'health', input: object): Promise<T> {
  const { status, cache, data } = await page.evaluate(async ({ kind, input }) => {
    const reply = await fetch('/api/v1/reference-' + kind, {
      method: 'QUERY', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
      body: JSON.stringify(input),
    })
    return { status: reply.status, cache: reply.headers.get('cache-control'), data: await reply.text() }
  }, { kind, input })
  expect(status, data.slice(0, 180)).toBe(200)
  expect(cache).toContain('no-store')
  return JSON.parse(data)
}

test('段落とセルで同じ合計を読み、再取得と輸出解除に応じて式も再計算する', async ({ page, library: _ }) => {
  const { source, reader: original } = await seedLinkedInputs(page)
  const errors: Error[] = []
  page.on('pageerror', e => errors.push(e))
  await open(page)
  const paragraph = ref(page, 'inline0000A')
  const linkedCell = ref(page, 'lookup0000A')
  const result = reader(page).getByRole('cell').last()
  await expect(paragraph).toHaveText('72')
  await expect(reader(page).getByText('合計は72です。', { exact: true })).toBeVisible()
  await expect(linkedCell).toContainText('72')
  await expect(result).toHaveText('73')
  const updated: EditableBody = JSON.parse(JSON.stringify(source).replace('"text":"24"', '"text":"25"'))
  await replaceBody(page, life.key, updated)
  await button(paragraph, '再取得').click()
  await expect(paragraph).toContainText('73')
  await expect(linkedCell).toContainText('73')
  await expect(result).toHaveText('74')
  await replaceBody(page, life.key, { ...updated, metadata: { exports: [] } })
  await button(paragraph, '再取得').click()
  await expect(paragraph).toContainText('輸出が見つかりません')
  await expect(result).not.toHaveText('74')
  await expect(linkedCell).not.toContainText('73')
  await replaceBody(page, life.key, source)
  await button(paragraph, '再取得').click()
  await expect(result).toHaveText('73')
  await edit(page, '基本')
  const editor = form(page).getByRole('textbox', { name: '本文', exact: true })
  await expect(editor.locator('[data-reference="import"]')).toHaveCount(2)
  await expect(editor).toContainText('73')
  expect((await snapshot(page, money.key)).body).toEqual(original)
  expect(errors).toEqual([])
})

test('同じ文字列が繰り返されたら旧表示を捨て、取寄の再選択を促す', async ({ page, library: _ }) => {
  const { source, reader: body } = await seedLinkedInputs(page)
  const target = { kind: 'range', parent: 'Cell000009A',
    start: { key: 'Cell000008A', offset: 1 }, end: { key: 'Cell000008A', offset: 4 } } as const
  const basis = (await wire()).range_basis(life.key, source, target)
  const p = body['doc-root'].children[0]
  if (p.type !== 'paragraph') throw new Error('paragraph')
  p.children[1] = { type: 'inline_reference', key: 'inline0000A', ref: { kind: 'retrieve', document: life.key, target, basis } }
  await replaceBody(page, money.key, body)
  await open(page)
  const paragraph = ref(page, 'inline0000A')
  await expect(paragraph).toContainText('ery')
  await replaceBody(page, life.key, JSON.parse(JSON.stringify(source).replace('"Beryl"', '"BerylBeryl"')))
  await button(paragraph, '再取得').click()
  await expect(paragraph).toContainText('再選択')
  await expect(paragraph).not.toContainText('ery')
  expect(JSON.stringify((await snapshot(page, money.key)).body)).not.toContain('ery')
})

test('同じ輸出の段落と通常セルを別々に数え、未参照の式と参照切れを再検査する', async ({ page, library: _ }) => {
  const { source, reader: body } = await seedLinkedInputs(page)
  const query = { document: life.key, export_id: source.metadata!.exports![0].id, limit: 1 }
  const first = await inspect<UsagePage>(page, 'usages', query)
  expect(first).toMatchObject({ total: 2, documents: 1, imports: 2, retrieves: 0 })
  const second = await inspect<UsagePage>(page, 'usages', { ...query, offset: 1, version: first.version })
  expect([...first.items, ...second.items].map(x => x.key)).toEqual(['inline0000A', 'lookup0000A'])
  const table = body['doc-root'].children[1]
  if (table.type !== 'table') throw new Error('table')
  const key = nodeKey()
  table.body.rows[0].cols.push({ type: 'function_cell', key, formula: { language_version: 1, source: '1 / 0' } })
  await replaceBody(page, money.key, body)
  await replaceBody(page, life.key, { ...source, metadata: { exports: [] } })
  const check = () => inspect<HealthPage>(page, 'health', { book: book.key })
  const health = await check()
  expect(health.unchecked).toBe(0)
  expect(health.items).toContainEqual(expect.objectContaining({ document: money.key, key, category: 'formula' }))
  for (const site of ['inline0000A', 'lookup0000A']) {
    expect(health.items).toContainEqual(expect.objectContaining({ document: money.key, key: site, issue: 'missing_export', category: 'broken' }))
  }
  table.body.rows[0].cols.pop()
  await replaceBody(page, money.key, body)
  await replaceBody(page, life.key, source)
  expect((await check()).items.filter(i => i.document === money.key)).toEqual([])
})

const editor = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const tab = (page: Page) => form(page).getByRole('tab', { name: '参照', exact: true })
async function command(page: Page, label: string) {
  await tab(page).click()
  await button(form(page).getByRole('toolbar', { name: '本文の書式' }), label).click()
}
async function fromLife(page: Page, label: string) {
  await command(page, label)
  const modal = page.locator('dialog.reference-dialog')
  await modal.getByRole('searchbox', { name: 'リンク先を検索' }).fill(life.title)
  await modal.getByRole('button', { name: new RegExp(life.title) }).click()
  return modal
}
async function save(page: Page) {
  const committed = page.waitForResponse(response =>
    new URL(response.url()).pathname === editPath(money.key) && response.request().method() === 'POST')
  await button(form(page), '保存').click()
  expect((await committed).status()).toBe(200)
  await expect(button(form(page), '保存')).toBeDisabled()
  return (await snapshot(page, money.key)).body!
}

test('参照元から同じ文書内の2番目の利用箇所を開く', async ({ page, library: _ }) => {
  const { source } = await seedLinkedInputs(page)
  await entry(tree(page), life.title).dblclick()
  await edit(page, '基本')
  await command(page, '参照元')
  const modal = page.getByRole('dialog', { name: '参照元' })
  await expect(modal).toContainText('1文書・2か所')
  await modal.getByLabel('絞り込み').selectOption(source.metadata!.exports![0].id)
  const item = modal.getByRole('listitem').filter({ hasText: 'lookup0000A' })
  await button(item, '利用箇所を開く').click()
  await expect(modal).toBeHidden()
  await expect(ref(page, 'lookup0000A')).toBeInViewport()
  await expect(ref(page, 'lookup0000A')).toContainText('72')
})

test('Book の健全性で未参照の式を検出し、修復後に再検査する', async ({ page, library: _ }) => {
  const { reader: body } = await seedLinkedInputs(page)
  const table = body['doc-root'].children[1]
  if (table.type !== 'table') throw new Error('table')
  table.body.rows[0].cols.push({ type: 'function_cell', key: 'broken0000A', formula: { language_version: 1, source: '1 / 0' } })
  await replaceBody(page, money.key, body)
  await button(page, '参照の健全性').click()
  const modal = page.getByRole('dialog', { name: '参照の健全性' })
  const item = modal.getByRole('listitem').filter({ hasText: 'broken0000A' })
  await expect(item).toContainText('計算エラー')
  await expect(item).toContainText(money.title)
  await expect(item.getByRole('button', { name: '元の式を開く' })).toHaveCount(0)
  table.body.rows[0].cols.pop()
  await replaceBody(page, money.key, body)
  await button(modal, '再検査').click()
  await expect(modal).toContainText('検出項目はありません')
  await expect(item).toHaveCount(0)
})

test('他文書の通常セルから文字の一部を取寄し、下書きを保存し直す', async ({ page, library: _ }) => {
  const { reader: body } = await seedLinkedInputs(page)
  const paragraph = body['doc-root'].children[0]
  if (paragraph.type !== 'paragraph') throw new Error('paragraph')
  paragraph.children = [{ type: 'text', key: nodeKey(), text: '符号は' }]
  await replaceBody(page, money.key, body)
  await open(page)
  await edit(page, '基本')
  await editor(page).getByText('符号は', { exact: true }).click()
  await page.keyboard.press('End')
  const modal = await fromLife(page, '取寄')
  await modal.getByLabel('対象の種類').selectOption('range')
  await modal.getByLabel('段落・通常セル').selectOption('Cell000009A')
  const input = modal.getByRole('textbox', { name: /原文（文字を選択）/ })
  await input.focus()
  await input.press('Home')
  await input.press('ArrowRight')
  for (let i = 0; i < 3; i++) await input.press('Shift+ArrowRight')
  await button(modal, '選択した文字範囲を採用').click()
  await expect(modal.locator('.reference-preview').last()).toContainText('ery')
  await button(modal, '挿入').click()
  await expect(editor(page).locator('[data-reference="retrieve"]')).toContainText('ery')
  const saved = await save(page)
  expect(saved['doc-root'].children[0]).toMatchObject({ type: 'paragraph', children: [
    { text: '符号は' },
    { type: 'inline_reference', ref: { kind: 'retrieve', target: {
      parent: 'Cell000009A', start: { key: 'Cell000008A', offset: 1 }, end: { key: 'Cell000008A', offset: 4 },
    }, basis: expect.stringMatching(/^[a-f0-9]{64}$/) } },
  ] })
  expect(JSON.stringify(saved)).not.toContain('ery')
})

test('編集中の文字選択を輸出し、左端に加筆しても選択した文字だけを保つ', async ({ page, library: _ }) => {
  const { reader: body } = await seedLinkedInputs(page)
  const paragraph = body['doc-root'].children[0]
  if (paragraph.type !== 'paragraph') throw new Error('paragraph')
  paragraph.children = [{ type: 'text', key: nodeKey(), text: '東の港から' }]
  await replaceBody(page, money.key, body)
  await open(page)
  await edit(page, '基本')
  await editor(page).getByText('東の港から', { exact: true }).click()
  await page.keyboard.press('Home')
  for (let i = 0; i < 3; i++) await page.keyboard.press('Shift+ArrowRight')
  await command(page, '輸出')
  const modal = page.locator('dialog.reference-dialog')
  await modal.getByLabel('表示名').fill('出発地')
  await expect(modal.locator('.reference-preview')).toContainText('東の港')
  await button(modal, '輸出を保存').click()
  await editor(page).getByText('東の港から', { exact: true }).click()
  await page.keyboard.press('Home')
  await page.keyboard.insertText('朝、')
  const saved = await save(page)
  expect(saved.metadata!.exports![0].target).toMatchObject({ kind: 'range', start: { offset: 2 }, end: { offset: 5 } })
})

for (const editIssue of [false, true]) {
  test('健全性から関数セルを直接' + (editIssue ? '編集する' : '開く'), async ({ page, library: _ }) => {
    const { reader: body } = await seedLinkedInputs(page)
    const table = body['doc-root'].children[1]
    if (table.type !== 'table') throw new Error('table')
    table.body.rows[0].cols.push({ type: 'function_cell', key: 'broken0000A', formula: { language_version: 1, source: '1 / 0' } })
    await replaceBody(page, money.key, body)
    await button(page, '参照の健全性').click()
    const modal = page.getByRole('dialog', { name: '参照の健全性' })
    const item = modal.getByRole('listitem').filter({ hasText: 'broken0000A' })
    await button(item, editIssue ? '問題箇所を編集' : '問題箇所を開く').click()
    await expect(modal).toBeHidden()
    if (editIssue) {
      await expect(page.locator('dialog.formula-window').getByRole('textbox', { name: '式', exact: true })).toHaveValue('1 / 0')
    } else {
      const cell = ref(page, 'broken0000A')
      await expect(cell).toBeFocused()
      await expect(cell).toBeInViewport()
    }
  })
}

test('輸出された実セルを空の通常セルに挿入し、保存前の式に反映する', async ({ page, library: _ }) => {
  const { source, reader: body } = await seedLinkedInputs(page)
  const table = body['doc-root'].children[1]
  if (table.type !== 'table') throw new Error('table')
  const cell = table.body.rows[0].cols[0]
  if (cell.type !== 'table_cell') throw new Error('cell')
  cell.children = []
  await replaceBody(page, money.key, body)
  await open(page)
  await edit(page, '基本')
  await editor(page).locator('td').first().click()
  const modal = await fromLife(page, '輸入')
  const id = source.metadata!.exports![0].id
  await modal.getByLabel('輸出定義').selectOption(id)
  await expect(modal).toContainText('セル内に挿入')
  await button(modal, '挿入').click()
  const cells = editor(page).locator('td')
  await expect(cells.first().locator('[data-reference="import"]')).toContainText('72')
  await expect(cells.last()).toContainText('73')
  const saved = (await save(page))['doc-root'].children[1]
  if (saved.type !== 'table') throw new Error('saved table')
  expect(saved.body.rows[0].cols[0]).toMatchObject({ children: [
    { type: 'inline_reference', ref: { kind: 'import', export_id: id, document: life.key } },
  ] })
})

for (const row of [false, true]) {
  test((row ? '行スニペット' : '矩形の取寄') + 'で元の表の計算結果を選んで保存する', async ({ page, library: _ }) => {
    const { reader: body } = await seedLinkedInputs(page)
    body['doc-root'].children = [{ type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '集計' }] }]
    await replaceBody(page, money.key, body)
    await open(page)
    await edit(page, '基本')
    await editor(page).getByText('集計', { exact: true }).click()
    await page.keyboard.press('End')
    const modal = await fromLife(page, row ? 'スニペット' : '取寄')
    if (row) await modal.getByLabel('抜粋元').selectOption('rows')
    else await modal.getByLabel('対象の種類').selectOption('rect')
    await modal.getByRole('combobox', { name: '表', exact: true }).selectOption('report0000A')
    await modal.getByRole('button', { name: /^3行 1列/ }).click()
    if (!row) await modal.getByRole('button', { name: /^3行 2列/ }).click()
    await expect(modal.locator('.reference-preview').last()).toContainText('72')
    await button(modal, '挿入').click()
    const target = row ? { kind: 'row', keys: ['Cell000031A'] } : {
      kind: 'rect', width: 2, height: 1, owners: [{ key: 'totalCell0A' }, { key: 'meanValue0A' }],
    }
    const saved = await save(page)
    expect(saved['doc-root'].children[1]).toMatchObject({ type: 'block_reference', ref: {
      kind: row ? 'snippet' : 'retrieve', target: { ...target, table: 'report0000A' },
    } })
    expect(JSON.stringify(saved)).not.toContain('total(')
  })
}

test('展開検索から折りたたみ内の文中参照を開き、元表から挿入位置に戻る', async ({ page, library: _ }) => {
  const { source, reader: body } = await seedLinkedInputs(page)
  source.metadata!.exports![0].target = { kind: 'cell', table: 'people0000A', key: 'Cell000014A' }
  const first = body['doc-root'].children[0]
  if (first.type !== 'paragraph') throw new Error('paragraph')
  first.children = [first.children[1]]
  body['doc-root'].children = [{ type: 'collapse', key: nodeKey(), title: '役職', default_close: true, children: [first] }]
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, body)
  await page.getByRole('button', { name: /^詳細検索/ }).click()
  const search = page.getByRole('dialog', { name: '詳細検索' })
  await search.getByRole('radio', { name: /現在のBook/ }).check()
  await search.getByRole('searchbox').fill('Leader')
  await search.getByRole('checkbox', { name: '参照を展開して検索' }).check()
  await button(search, '検索する').click()
  const hits = page.getByRole('region', { name: '検索結果' })
  await hits.getByRole('button', { name: new RegExp(money.title) }).click()
  const value = ref(page, 'inline0000A')
  await expect(value).toBeInViewport()
  await expect(value).toContainText('Leader')
  await button(value, '元を開く').click()
  await expect(article(page, life.title).locator('[data-anchor="people0000A"]')).toBeInViewport()
  await button(page, '参照の挿入位置へ戻る').click()
  await expect(value).toBeInViewport()
  await expect(value).toContainText('Leader')
})

test('文中参照の計算エラーから別文書の元の式へ移動する', async ({ page, library: _ }) => {
  const { source } = await seedLinkedInputs(page)
  const report = source['doc-root'].children[1]
  if (report.type !== 'table') throw new Error('table')
  const total = report.body.rows[2].cols[0]
  if (total.type !== 'function_cell') throw new Error('formula')
  total.formula.source = '1 / 0'
  await replaceBody(page, life.key, source)
  await button(page, '参照の健全性').click()
  const modal = page.getByRole('dialog', { name: '参照の健全性' })
  const item = modal.getByRole('listitem').filter({ hasText: 'inline0000A' })
  await expect(item).toContainText(money.title)
  await expect(item).toContainText(life.title)
  await button(item, '元の式を開く').click()
  const cell = article(page, life.title).locator('[data-anchor="totalCell0A"]')
  await expect(cell).toBeFocused()
  await expect(cell).toBeInViewport()
})

test('輸入と式の直接入力から、利用側と同じキーを持つ別文書の原式を特定する', async ({ page, library: _ }) => {
  const { source, reader: draft } = await seedDirectInputs(page)
  const from = source['doc-root'].children[0], to = draft['doc-root'].children[0]
  if (from.type !== 'paragraph' || to.type !== 'paragraph') throw new Error('paragraph')
  const original = from.children[1], usage = to.children[1]
  if (original.type !== 'inline_function' || usage.type !== 'inline_function') throw new Error('function')
  const key = original.outputs[0].key
  expect(usage.outputs[0].key).toBe(key)
  original.outputs[0].formula.source = '1 / 0'
  const imported = nodeKey()
  to.children.push({ type: 'inline_reference', key: imported, ref: {
    kind: 'import', document: life.key, export_id: source.metadata!.exports![0].id,
  } })
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, draft)
  const pageData = await inspect<HealthPage>(page, 'health', { book: book.key })
  for (const site of [key, imported]) {
    const item = pageData.items.find(item => item.document === money.key && item.key === site)
    expect(item?.source).toMatchObject({ document: life.key, cell: key })
  }
  await button(page, '参照の健全性').click()
  const modal = page.getByRole('dialog', { name: '参照の健全性' })
  const item = modal.getByRole('listitem').filter({ hasText: money.title })
    .filter({ hasText: key }).filter({ hasNotText: imported })
  await button(item, '元の式を編集').click()
  await expect(expression(page)).toHaveValue('1 / 0')
})

test('両サーバーの再起動後も文中の「元を開く」で折りたたみ内の段落へ移動する', async ({ page, library }) => {
  const { source } = await seedLinkedInputs(page)
  const parent = nodeKey(), key = nodeKey()
  source['doc-root'].children.push(
    { type: 'collapse', key: nodeKey(), title: '無関係', default_close: true, children: [
      { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '別の段落' }] },
    ] },
    { type: 'collapse', key: nodeKey(), title: '出典', default_close: true, children: [
      { type: 'paragraph', key: parent, children: [{ type: 'text', key, text: '合計は72です。' }] },
    ] })
  source.metadata!.exports![0].target = { kind: 'range', parent, start: { key, offset: 3 }, end: { key, offset: 5 } }
  await replaceBody(page, life.key, source)
  await library.restart()
  await library.restartContent()
  await open(page)
  const value = ref(page, 'inline0000A')
  await expect(value).toHaveText('72')
  await expect(reader(page).getByRole('cell').last()).toHaveText('73')
  await button(value, '元を開く').click()
  const original = article(page, life.title)
  await expect(original.getByText('合計は72です。', { exact: true })).toBeInViewport()
  await expect(original.getByText('別の段落', { exact: true })).toBeHidden()
  await button(page, '参照の挿入位置へ戻る').click()
  await expect(value).toBeInViewport()
  await expect(value).toHaveText('72')
})

test('参照の版照合に失敗しても独立した式を計算し、再取得後に依存する式を復元する', async ({ page, library: _ }) => {
  const { reader: body } = await seedLinkedInputs(page)
  const table = body['doc-root'].children[1]
  if (table.type !== 'table') throw new Error('table')
  table.body.rows[0].cols.push({ type: 'function_cell', key: nodeKey(), formula: { language_version: 1, source: '6 * 7' } })
  await replaceBody(page, money.key, body)
  const path = '**/api/v1/reference-sources'
  await page.route(path, route => route.request().postDataJSON().check ? route.fulfill({ status: 409 }) : route.continue())
  await open(page)
  const cells = reader(page).getByRole('cell')
  await expect(ref(page, 'inline0000A')).toContainText('参照先を利用できません')
  await expect(cells.nth(1).locator('.formula-error')).toBeVisible()
  await expect(cells.last()).toHaveText('42')
  await page.unroute(path)
  await button(ref(page, 'inline0000A'), '再取得').click()
  await expect(cells.nth(1)).toHaveText('73')
  await expect(cells.last()).toHaveText('42')
})

test('太字の途中への輸入を保存し、参照タブから折りたたみ内の元セルを開く', async ({ page, library: _ }) => {
  const { source, reader: body } = await seedLinkedInputs(page)
  const people = source['doc-root'].children[0]
  source['doc-root'].children[0] = {
    type: 'collapse', key: nodeKey(), title: 'プロフィール一覧', default_close: true, children: [people],
  }
  const definition = source.metadata!.exports![0]
  definition.target = { kind: 'range', parent: 'Cell000009A',
    start: { key: 'Cell000008A', offset: 1 }, end: { key: 'Cell000008A', offset: 4 } }
  const first = body['doc-root'].children[0]
  if (first.type !== 'paragraph') throw new Error('paragraph')
  first.children = [{ type: 'strong', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '左右' }] }]
  body['doc-root'].children = [first]
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, body)
  await open(page)
  await edit(page, '基本')
  await editor(page).getByText('左右', { exact: true }).click()
  await page.keyboard.press('Home')
  await page.keyboard.press('ArrowRight')
  const modal = await fromLife(page, '輸入')
  await modal.getByLabel('輸出定義').selectOption(definition.id)
  await expect(modal.locator('.reference-preview').last()).toContainText('ery')
  await button(modal, '挿入').click()
  const saved = (await save(page))['doc-root'].children[0]
  expect(saved).toMatchObject({ type: 'paragraph', children: [
    { type: 'strong', children: [{ text: '左' }] }, { type: 'inline_reference', ref: { export_id: definition.id } },
    { type: 'strong', children: [{ text: '右' }] },
  ] })
  await expect(editor(page).locator('[data-reference="import"]')).toContainText('ery')
  await button(editor(page), '輸入を選択').click()
  await command(page, '元を開く')
  await expect(article(page, life.title).getByText('Beryl', { exact: true })).toBeInViewport()
})

// The link and the range have the same address after a heading became a paragraph.
// Opening the range must still work, including when its text is itself a link.
async function seedFormerHeading(page: Page) {
  const anchor = nodeKey(), key = nodeKey()
  const parent = money.anchor
  await replaceBody(page, money.key, {
    schema_version: 13,
    'doc-root': { type: 'section', anchor, heading: { level: 1, title: '原文' }, children: [
      { type: 'collapse', key: nodeKey(), title: '出典', default_close: true, children: [
        { type: 'paragraph', key: parent, children: [
          { type: 'link', key: nodeKey(), href: 'sarcdoc:' + money.key + '#' + parent,
            children: [{ type: 'text', key, text: '旧見出し' }] },
        ] },
      ] },
    ] },
    metadata: { exports: [{ id: exportId, name: '引用', target: {
      kind: 'range', parent, start: { key, offset: 0 }, end: { key, offset: 4 },
    } }] },
  })
  await replaceBody(page, life.key, {
    schema_version: 13,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '利用側' }, children: [
      { type: 'paragraph', key: nodeKey(), children: [
        { type: 'inline_reference', key: nodeKey(), ref: { kind: 'import', document: money.key, export_id: exportId } },
      ] },
    ] },
  })
  return anchor
}

test('旧見出しの URL と輸入したリンクでは段落を開かず、「元を開く」では同じ段落へ戻る', async ({ page, library }) => {
  const root = await seedFormerHeading(page)
  const address = new URL('/', library.url)
  address.searchParams.set('read', 'sprite-owner/sousarc/sprites-ideas/sprites-culture/sprites-money')
  address.hash = money.anchor
  await page.goto(address.href)
  const missing = page.getByRole('status').filter({ hasText: '見つかりません' })
  const original = reader(page).locator('p', { hasText: '旧見出し' })
  await expect(missing).toBeVisible()
  await expect(original).toHaveCount(1)
  await expect(original).toBeHidden()
  await page.evaluate(anchor => { location.hash = anchor }, root)
  await expect(missing).toHaveCount(0)
  await expect(reader(page).getByRole('heading', { name: '原文' })).toBeInViewport()

  await entry(tree(page), life.title).dblclick()
  const imported = article(page, life.title).locator('[data-reference="import"]')
  await imported.getByRole('link', { name: '旧見出し' }).click()
  await expect(missing).toBeVisible()
  await expect(original).toBeHidden()
  await button(missing, '閉じる').click()
  await expect(missing).toHaveCount(0)
  await button(page, '参照の挿入位置へ戻る').click()
  await button(imported, '元を開く').click()
  await expect(original).toBeInViewport()
  await expect(missing).toHaveCount(0)
})

test('既存の編集タブで旧見出しへのリンク切れを通知し、参照元への移動だけで段落を展開する', async ({ page, library: _ }) => {
  await seedFormerHeading(page)
  await open(page)
  await edit(page, '基本')
  const original = editor(page).locator('p', { hasText: '旧見出し' })
  await expect(original).toHaveCount(1)
  await button(editor(page), '出典').click()
  await expect(original).toBeHidden()
  await button(page, '新しいタブを開く').click()
  await entry(tree(page), life.title).dblclick()
  const imported = article(page, life.title).locator('[data-reference="import"]')
  await imported.getByRole('link', { name: '旧見出し' }).click()
  const missing = form(page).getByRole('status').filter({ hasText: '見つかりません' })
  await expect(missing).toBeVisible()
  await expect(original).toBeHidden()
  await readerTabList(page).getByRole('tab', { name: life.title }).click()
  await button(imported, '元を開く').click()
  await expect(original).toBeInViewport()
  await expect(missing).toHaveCount(0)
  await expect(readerTabList(page).getByRole('tab', { name: money.title })).toHaveCount(1)
})

test('式に直接結び付けた入力を参照元から選び、関数セルの式を開く', async ({ page, library: _ }) => {
  await seedDirectInputs(page)
  await entry(tree(page), life.title).dblclick()
  await edit(page, '基本')
  await command(page, '参照元')
  const modal = page.getByRole('dialog', { name: '参照元' })
  await expect(modal).toContainText('1文書・3か所')
  const item = modal.getByRole('listitem').filter({ hasText: 'result0000A' })
  await button(item, '利用箇所を編集').click()
  await expect(expression(page)).toHaveValue('selected().inner()')
})

test('直接入力の輸出解除後に健全性から式を開き、元の指定を確認できる', async ({ page, library: _ }) => {
  const { source } = await seedDirectInputs(page)
  await button(page, '新しいタブを開く').click()
  await open(page)
  await expect(ref(page, 'output0000A')).toHaveText('73')
  await expect(ref(page, 'result0000A').locator('strong')).toHaveText('24')
  await expect(ref(page, 'output0001A')).toContainText('Beryllium')
  await replaceBody(page, life.key, { ...source, metadata: { exports: [] } })
  await readerTabList(page).getByRole('tab', { name: book.title }).click()
  await button(page, '参照の健全性').click()
  const modal = page.getByRole('dialog', { name: '参照の健全性' })
  const item = modal.getByRole('listitem').filter({ hasText: 'output0000A' })
  await expect(item).toContainText('輸出が見つかりません')
  await button(item, '問題箇所を編集').click()
  await expect(expression(page)).toHaveValue('selected().number() + 1')
})

test('Book で同じ旧見出しへの本文リンクを個別に修正し、検出を2→1→0件にして取寄を維持する', async ({ page, library: _ }) => {
  const anchor = nodeKey(), parent = nodeKey(), text = nodeKey()
  const source: EditableBody = { schema_version: 13,
    'doc-root': { type: 'section', anchor, heading: { level: 1, title: '原文' }, children: [
      { type: 'collapse', key: nodeKey(), default_close: true, children: [
        { type: 'paragraph', key: parent, children: [{ type: 'text', key: text, text: '旧見出し' }] },
      ] },
    ] },
  }
  const target = { kind: 'range', parent, start: { key: text, offset: 0 }, end: { key: text, offset: 4 } } as const
  const basis = (await wire()).range_basis(life.key, source, target)
  const whole = 'sarcdoc:' + life.key, href = whole + '#' + parent
  const first = nodeKey(), second = nodeKey(), retrieved = nodeKey()
  const paragraph: Extract<BlockNode<true>, { type: 'paragraph' }> = { type: 'paragraph', key: nodeKey(), children: [
    { type: 'text', key: nodeKey(), text: '前😀 ' },
    { type: 'link', key: first, href, children: [{ type: 'text', key: nodeKey(), text: '一つ目' }] },
    { type: 'link', key: second, href, children: [
      { type: 'strong', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '二つ' }] },
      { type: 'text', key: nodeKey(), text: '目' },
    ] },
    { type: 'inline_reference', key: retrieved, ref: { kind: 'retrieve', document: life.key, target, basis } },
  ] }
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, { schema_version: 13, 'doc-root': {
    type: 'section', anchor: nodeKey(), heading: { level: 1, title: '利用側' }, children: [paragraph],
  } })
  const modal = page.getByRole('dialog', { name: '参照の健全性' })
  const item = (key: string) => modal.getByRole('listitem').filter({ hasText: key })
  const check = async (count: number) => {
    await readerTabList(page).getByRole('tab', { name: book.title }).click()
    await button(page, '参照の健全性').click()
    await expect(modal).toContainText('検出 ' + count + '件 ・ 未検査 0文書')
  }
  await check(2)
  await expect(item(second)).toContainText('本文リンク')
  await button(item(second), '問題箇所を開く').click()
  await expect(reader(page).getByRole('link', { name: '二つ目' })).toBeFocused()
  await expect(ref(page, retrieved)).toContainText('旧見出し')
  await button(ref(page, retrieved), '元を開く').click()
  await expect(article(page, life.title).getByText('旧見出し', { exact: true })).toBeInViewport()

  await check(2)
  for (const [key, index, replacement, remaining] of [
    [second, 2, whole + '#' + anchor, 1], [first, 1, whole, 0],
  ] as const) {
    await button(item(key), '問題箇所を編集').click()
    const dialog = page.getByRole('dialog', { name: 'リンクの編集' })
    await dialog.getByText('リンク先を直接入力', { exact: true }).click()
    const input = dialog.getByLabel('内部リンク先')
    await expect(input).toHaveValue(href)
    await input.fill(replacement)
    await button(dialog, 'リンクを適用').click()
    await expect(dialog).toBeHidden()
    const saved = await save(page)
    const expected = paragraph.children[index]
    if (expected.type !== 'link') throw new Error('expected link')
    expected.href = replacement
    expect(saved['doc-root'].children).toEqual([paragraph])
    await check(remaining)
    await expect(item(key)).toHaveCount(0)
  }
  await button(modal, '再検査').click()
  await expect(modal).toContainText('検出項目はありません')
})
