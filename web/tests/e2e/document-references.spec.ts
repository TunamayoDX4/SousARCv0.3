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
