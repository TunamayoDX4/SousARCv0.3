import { expect, type Page } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { article, book, edit, entry, form, life, money, snapshot, test, tree, wire } from './editor-library.ts'
import { nodeKey, replaceBody, seedLinkedInputs } from './reference-library.ts'
import type { EditableBody } from '../../src/reader/types.ts'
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
  await expect(paragraph).toContainText('72')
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
