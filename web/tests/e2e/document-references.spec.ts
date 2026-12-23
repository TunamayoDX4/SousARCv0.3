import { expect, type Page } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { article, book, edit, entry, form, life, money, snapshot, test, tree } from './editor-library.ts'
import { displayNumber, exportId, nodeKey, replaceBody, seedReferences, sourceText } from './reference-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1160, height: 960 } })

const reader = (page: Page) => article(page, money.title)
const view = (page: Page, kind: string) => reader(page).locator(`[data-reference="${kind}"]`)
const endpoint = '/api/v1/reference-sources'

test('原文だけを保存し、表示時に取得を集約して目次と計算済みの参照を描く', async ({ page, library: _ }) => {
  const { destination, anchor } = await seedReferences(page)
  const queries: string[][] = []
  const errors: Error[] = []
  page.on('pageerror', error => errors.push(error))
  page.on('request', request => {
    if (new URL(request.url()).pathname === endpoint) queries.push(request.postDataJSON().keys)
  })
  const batch = page.waitForResponse(r => new URL(r.url()).pathname === endpoint && r.request().method() === 'QUERY')
  await entry(tree(page), money.title).dblclick()
  await expect(view(page, 'index').getByRole('button', { name: '出発' })).toBeVisible()
  const response = await batch
  expect(response.status()).toBe(200)
  expect(response.headers()['cache-control']).toContain('no-store')
  expect(await response.json()).toMatchObject({ sources: [{ key: life.key, title: life.title, body: { schema_version: 11 } }] })
  await expect(view(page, 'import')).toContainText(sourceText)
  await expect(view(page, 'import').getByRole('cell')).toHaveText(displayNumber)
  await expect(view(page, 'retrieve').getByRole('cell')).toHaveText(displayNumber)
  await expect(view(page, 'snippet')).toContainText(sourceText)
  await expect(view(page, 'snippet').getByRole('link')).toHaveAttribute('href', 'sarcdoc:' + life.key)
  expect(queries.flat()).toEqual([life.key])
  expect(queries).toContainEqual([])
  await expect(reader(page).locator(`[data-anchor="${anchor}"]`)).toHaveCount(1)
  const index = view(page, 'index')
  await expect(index.getByRole('button', { name: '北の港' })).toHaveCount(0)
  await index.getByRole('button', { name: /下位の見出し/ }).click()
  await expect(index.getByRole('button', { name: '出発' })).toBeHidden()
  await index.getByRole('button', { name: /下位の見出し/ }).click()
  await index.getByRole('button', { name: '出発' }).click()
  await expect(reader(page).getByRole('heading', { name: '出発' })).toBeInViewport()
  const saved = await snapshot(page, money.key)
  expect(saved.body?.['doc-root']).toEqual(destination['doc-root'])
  expect(JSON.stringify(saved.body)).not.toContain(sourceText)
  await edit(page, '基本')
  const body = form(page).getByRole('textbox', { name: '本文', exact: true })
  await expect(body.locator('[data-reference="import"]')).toContainText(sourceText)
  await expect(body.locator('[data-reference="snippet"]')).toContainText(sourceText)
  const before = queries.length
  await body.getByRole('heading', { name: '出発' }).click()
  await page.keyboard.press('End')
  await page.keyboard.insertText('の日')
  await expect(body.locator('[data-reference="index"]').getByRole('button', { name: '出発の日' })).toBeVisible()
  await expect(body.locator('[data-reference="import"]')).toContainText(sourceText)
  expect(queries).toHaveLength(before)
  expect(errors).toEqual([])
})

test('再取得は元文書の変更に追従し、同名で作り直した輸出に接続しない', async ({ page, library: _ }) => {
  const { source } = await seedReferences(page)
  await entry(tree(page), money.title).dblclick()
  const imported = view(page, 'import')
  await expect(imported).toContainText(sourceText)
  const updated = JSON.parse(JSON.stringify(source).replace(sourceText, '隊長は茜'))
  await replaceBody(page, life.key, updated)
  await button(imported, '再取得').click()
  await expect(imported).toContainText('隊長は茜')
  await expect(imported).not.toContainText(sourceText)
  const definition = updated.metadata.exports[0]
  expect(definition.id).toBe(exportId)
  await replaceBody(page, life.key, { ...updated, metadata: { exports: [] } })
  definition.id = '01900123-4567-7000-8000-000000000012'
  await replaceBody(page, life.key, updated)
  await button(imported, '再取得').click()
  await expect(imported).toContainText('輸出が見つかりません')
  await expect(imported).not.toContainText('隊長は茜')
  await expect(view(page, 'retrieve')).toContainText(displayNumber)
})

test('拒否と失効では以前の値を残さず、閲覧不能の箇所を区別しない', async ({ page, library: _ }) => {
  const { destination } = await seedReferences(page)
  const section = destination['doc-root'].children[1]
  if (section.type !== 'section') throw new Error('expected a section')
  section.children.push({ type: 'block_reference', key: nodeKey(), ref: {
    kind: 'index', document: '01900123-4567-7000-8000-000000000099',
  } })
  await replaceBody(page, money.key, destination)
  await entry(tree(page), money.title).dblclick()
  await expect(view(page, 'import')).toContainText(sourceText)
  await expect(view(page, 'index').last()).toContainText('参照先を利用できません')
  await page.evaluate(() => window.dispatchEvent(new Event('sousarc-session-expired')))
  await expect(page.locator('.reference-view')).toHaveCount(0)
  await expect(page.locator('body')).not.toContainText(sourceText)
})

test('詳細検索で展開を選ぶと利用側にヒットし、元の節と挿入位置の間を移動できる', async ({ page, library: _ }) => {
  const { anchor, destination, imported: insertion } = await seedReferences(page, life.key, false)
  const section = destination['doc-root'].children[1]
  if (section.type !== 'section') throw new Error('expected a section')
  section.children = [
    { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '出発の準備を続ける。'.repeat(320) }] },
    { type: 'collapse', key: nodeKey(), title: '隊員', default_close: true, children: [section.children[0]] },
  ]
  await replaceBody(page, money.key, destination)
  await page.getByRole('button', { name: /^詳細検索/ }).click()
  const dialog = page.getByRole('dialog', { name: '詳細検索' })
  await dialog.getByRole('radio', { name: /現在のBook/ }).check()
  await dialog.getByRole('searchbox').fill(sourceText)
  const expand = dialog.getByRole('checkbox', { name: '参照を展開して検索' })
  await expect(expand).not.toBeChecked()
  await expand.check()
  const pending = page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/search' && r.request().method() === 'QUERY')
  await button(dialog, '検索する').click()
  const response = await pending
  expect(response.request().postDataJSON()).toMatchObject({ resolution: 'resolved', book: book.key })
  expect((await response.json()).hits).toEqual(expect.arrayContaining([
    expect.objectContaining({ anchor, reference_key: insertion, snippet: sourceText }),
  ]))
  const results = page.getByRole('region', { name: '検索結果' })
  const hit = results.getByRole('button', { name: new RegExp(money.title) })
  await expect(hit).toContainText(sourceText)
  await hit.click()
  const imported = view(page, 'import')
  await expect(imported).toBeInViewport()
  await expect(imported).toContainText(sourceText)
  await imported.getByRole('button', { name: /元を開く/ }).click()
  await expect(article(page, life.title).getByRole('heading', { name: '北の港' })).toBeInViewport()
  await button(page, '参照の挿入位置へ戻る').click()
  await expect(imported).toBeInViewport()
  await expect(imported).toContainText(sourceText)
})

test('同時に取得する文書の一つが残量を超えても小さい輸入を表示する', async ({ page, library: _ }) => {
  const { destination } = await seedReferences(page, life.key, false)
  await replaceBody(page, book.key, {
    schema_version: 11,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '大きな設定資料' }, children: [
      { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '資料'.repeat(2048) }] },
    ] },
  })
  const section = destination['doc-root'].children[1]
  if (section.type !== 'section') throw new Error('expected a section')
  destination['doc-root'].children = [
    { type: 'block_reference', key: nodeKey(), ref: { kind: 'index', document: book.key } },
    section.children[0],
  ]
  await replaceBody(page, money.key, destination)
  // Keep the fixture small. Ask the real authority for the same result
  // a reader would receive with 4 KiB left in the current document.
  const reads: string[] = []
  const checks: string[] = []
  await page.route('**' + endpoint, async route => {
    const query = route.request().postDataJSON()
    if (query.check) {
      checks.push(...Object.keys(query.check))
      return route.continue()
    }
    reads.push(...query.keys)
    expect(query.bytes).toBeGreaterThanOrEqual(4096)
    return route.continue({ postData: JSON.stringify({ ...query, bytes: 4096 }) })
  })
  // The worker publishes both results only after checking the version of
  // the smaller document. Verify that response separately from rendering.
  const checked = page.waitForResponse(r => new URL(r.url()).pathname === endpoint &&
    r.request().method() === 'QUERY' && !!r.request().postDataJSON().check)
  await entry(tree(page), money.title).dblclick()
  expect((await checked).status()).toBe(200)
  await expect(view(page, 'index')).toContainText('参照の展開上限を超えました')
  await expect(view(page, 'import')).toContainText(sourceText)
  await expect(view(page, 'import').getByRole('cell')).toHaveText(displayNumber)
  expect(reads.sort()).toEqual([book.key, life.key].sort())
  expect(new Set(checks)).toEqual(new Set([life.key]))
})

test('外部取得の容量超過と照合時の版変更で古い本文を出さず再取得できる', async ({ page, library: _ }) => {
  const { source } = await seedReferences(page)
  await page.route('**' + endpoint, route => route.fulfill({ status: 413 }), { times: 1 })
  await entry(tree(page), money.title).dblclick()
  const imported = view(page, 'import')
  await expect(imported).toContainText('参照の展開上限を超えました')
  await expect(view(page, 'index').getByRole('button', { name: '出発' })).toBeVisible()
  let changed = false
  await page.route('**' + endpoint, async route => {
    if (!changed && route.request().postDataJSON().check) {
      changed = true
      await replaceBody(page, life.key, JSON.parse(JSON.stringify(source).replace(sourceText, '新版の隊長')))
    }
    await route.continue()
  })
  const conflict = page.waitForResponse(r => new URL(r.url()).pathname === endpoint && r.status() === 409)
  await button(imported, '再取得').click()
  await conflict
  await expect(view(page, 'index').getByRole('button', { name: '出発' })).toBeVisible()
  await expect(imported).toContainText('参照先を利用できません')
  await expect(reader(page)).not.toContainText(sourceText)
  await expect(reader(page)).not.toContainText(life.title)
  await button(imported, '再取得').click()
  await expect(imported).toContainText('新版の隊長')
  await expect(reader(page)).not.toContainText(sourceText)
})

test('編集中の版競合後も自文書目次は未保存の見出しだけを再計算する', async ({ page, library: _ }) => {
  const { index, imported, destination } = await seedReferences(page)
  await entry(tree(page), money.title).dblclick()
  await expect(view(page, 'import')).toContainText(sourceText)
  const reads: string[] = []
  await page.route('**' + endpoint, route => {
    const query = route.request().postDataJSON()
    if (query.check) return route.fulfill({ status: 409 })
    reads.push(...query.keys)
    return route.continue()
  })
  await edit(page, '基本')
  const editor = form(page).getByRole('textbox', { name: '本文', exact: true })
  const outline = editor.locator(`[data-reference-key="${index}"]`)
  const ref = editor.locator(`[data-reference-key="${imported}"]`)
  await expect(ref).toContainText('参照先を利用できません')
  await expect(outline.getByRole('button', { name: '出発', exact: true })).toBeVisible()
  await editor.getByRole('heading', { name: '出発' }).click()
  await page.keyboard.press('End')
  await page.keyboard.insertText('時刻')
  await expect(outline.getByRole('button', { name: '出発時刻', exact: true })).toBeVisible()
  await expect(ref).toContainText('参照先を利用できません')
  await expect(editor).not.toContainText(sourceText)
  await expect(editor).not.toContainText(life.title)
  expect(reads).toEqual([life.key])
  expect((await snapshot(page, money.key)).body?.['doc-root']).toEqual(destination['doc-root'])
})

test('輸入の取得が500でも表示済みの目次を保持し、後から開く外部目次を取得する', async ({ page, library: _ }) => {
  const { destination, index, imported } = await seedReferences(page, life.key, false)
  const section = destination['doc-root'].children[1]
  if (section.type !== 'section') throw new Error('expected a section')
  const external = nodeKey()
  await replaceBody(page, book.key, {
    schema_version: 11,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '寄港地' }, children: [] },
  })
  section.children = [
    { type: 'collapse', key: nodeKey(), title: '隊員を表示', default_close: true, children: [section.children[0]] },
    { type: 'collapse', key: nodeKey(), title: '航路を表示', default_close: true, children: [
      { type: 'block_reference', key: external, ref: { kind: 'index', document: book.key } },
    ] },
  ]
  await replaceBody(page, money.key, destination)
  const reads: string[] = []
  const checks: string[] = []
  await page.route('**' + endpoint, route => {
    const query = route.request().postDataJSON()
    if (query.check) checks.push(...Object.keys(query.check))
    reads.push(...query.keys)
    if (query.keys.includes(life.key)) return route.fulfill({ status: 500 })
    return route.continue()
  })
  await entry(tree(page), money.title).dblclick()
  const reference = (key: string) => reader(page).locator(`[data-reference-key="${key}"]`)
  const local = reference(index).getByRole('button', { name: '出発' })
  await expect(local).toBeVisible()
  expect(reads).toEqual([])
  await reader(page).getByText('隊員を表示', { exact: true }).click()
  await expect(reference(imported)).toContainText('取得できませんでした')
  await expect(local).toBeVisible()
  expect(reads).toEqual([life.key])
  await reader(page).getByText('航路を表示', { exact: true }).click()
  await expect(reference(external).getByRole('button', { name: '寄港地', exact: true })).toBeVisible()
  await expect(local).toBeVisible()
  await expect(reference(imported)).toContainText('取得できませんでした')
  expect(reads).toEqual([life.key, book.key])
  expect(checks).toEqual([book.key])
})

for (const engine of ['chromium', 'firefox', 'webkit'] as const) {
  test(`${engine} で別文書の目次とスニペットの出典をたどる`, async ({ page, library, playwright }) => {
    const { destination } = await seedReferences(page, life.key, false)
    const index = destination['doc-root'].children[0]
    if (index.type !== 'block_reference') throw new Error('expected an index')
    index.ref = { kind: 'index', document: life.key, open: 0 }
    await replaceBody(page, money.key, destination)
    const browser = await playwright[engine].launch()
    try {
      const tab = await browser.newPage({ ignoreHTTPSErrors: true, storageState: await page.context().storageState(),
        viewport: { width: 1160, height: 960 } })
      await tab.goto(library.url)
      await entry(tree(tab), money.title).dblclick()
      const contents = view(tab, 'index')
      const title = contents.getByRole('button', { name: '人物設定', exact: true })
      await expect(contents.locator('summary')).toHaveText('目次')
      await expect(title).toBeHidden()
      await contents.locator('summary').click()
      await expect(title).toBeVisible()
      await contents.getByRole('button', { name: /下位の見出し/ }).click()
      await contents.getByRole('button', { name: '北の港' }).click()
      await expect(article(tab, life.title).getByRole('heading', { name: '北の港' })).toBeInViewport()
      await button(tab, '参照の挿入位置へ戻る').click()
      const snippet = view(tab, 'snippet')
      await snippet.scrollIntoViewIfNeeded()
      await snippet.getByRole('link', { name: /出典/ }).click()
      await expect(article(tab, life.title).getByRole('heading', { name: '人物設定' })).toBeVisible()
      await button(tab, '参照の挿入位置へ戻る').click()
      await expect(snippet).toBeInViewport()
    } finally {
      await browser.close()
    }
  })
}
