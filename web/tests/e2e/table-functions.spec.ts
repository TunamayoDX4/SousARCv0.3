import { expect, type Page } from '@playwright/test'
import { randomBytes, randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { tablesIn } from '../../src/functions/values.ts'
import type { EditableBody } from '../../src/reader/types.ts'
import { button } from './auth-helpers.ts'
import { article, edit, editPath, entry, form, money, postDocument, snapshot, test, tree } from './editor-library.ts'
import { body, dialog, expression, replace, save, start } from './formula-helpers.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1024, height: 640 } })

// Keep the fixture's data, replacing formulas with editable cells so the first confirmation upgrades v10.
async function setup(page: Page, large = false) {
  const fixture: EditableBody = JSON.parse(readFileSync(
    new URL('../../../crates/ssdf/tests/fixtures/table-functions.json', import.meta.url), 'utf8'))
  const [people, report] = tablesIn(fixture)
  for (const row of report.body.rows) {
    row.cols = row.cols.map(cell => {
      if (cell.type !== 'function_cell') throw Error('Expected fixture formula')
      return { type: 'table_cell', key: cell.key, children: [] }
    })
  }
  if (large) {
    const key = () => randomBytes(8).toString('base64url')
    for (let i = 0; i < 270; i++) people.body.rows.push({
      type: 'table_row', key: key(), cols: Array.from({ length: 3 }, () => ({ type: 'table_cell', key: key(), children: [] })),
    })
  }
  const { body: original, revision } = await snapshot(page, money.key)
  const content: EditableBody = { schema_version: 10, 'doc-root': { ...original!['doc-root'], children: [people, report] } }
  expect(await postDocument(page, editPath(money.key), 'update', {
    request_id: randomUUID(), base_revision: revision, body: content,
  })).toBe(200)
  await entry(tree(page), money.title).dblclick()
  await expect(article(page, money.title).getByRole('table')).toHaveCount(2)
  await edit(page, '基本')
  const tables = body(page).getByRole('table')
  const modal = dialog(page)
  return { people: people.header.metadata.key, data: tables.first().locator('td'), cells: tables.nth(1).locator('td'),
    modal, field: expression(page), output: modal.locator('.formula-output').last(), insert: button(modal, '式に挿入') }
}

test('未保存の別表で先頭一致・一意・未一致時の代替を試し、取り消して再適用し、保存後も式を開く', async ({ page, library: _library }) => {
  const { people, data, cells, modal, field, output, insert } = await setup(page)
  await replace(data.nth(1), '25')
  await start(page, cells.first())
  await modal.getByLabel('参照する表').selectOption(people)
  await button(modal, '条件検索').click()
  await button(modal, '列見出し 1 名前').click()
  await button(modal, '列見出し 2 年齢').click()
  await modal.getByLabel('検索列の指定').selectOption('name')
  await modal.getByLabel('結果列の指定').selectOption('offset')
  await modal.getByLabel('照合方法').selectOption('prefix')
  await modal.getByLabel('取り出し方').selectOption('number')
  const term = modal.getByLabel('検索語', { exact: true })
  await term.fill('Ber')
  await insert.click()
  await expect(field).toHaveValue('lookup_row(table("people0000A"), "名前", "Ber", offset(1), "prefix").number()')
  await expect(output).toHaveText('25')
  await field.dispatchEvent('compositionstart')
  await field.press('Control+Enter')
  await field.press('Escape')
  await field.dispatchEvent('compositionend')
  await expect(modal).toBeVisible()
  await term.press('Enter')
  await term.press('Control+Enter')
  await expect(modal).toBeVisible()
  await modal.getByLabel('複数一致時').selectOption('unique')
  await modal.getByLabel('未一致時の代替の指定').selectOption('expression')
  await modal.getByLabel('未一致時の代替', { exact: true }).fill('0')
  await field.selectText()
  await insert.click()
  await expect(output.locator('.formula-error')).toBeVisible()
  await expect(button(modal, '確定')).toBeDisabled()
  await term.fill('Kai')
  await field.selectText()
  await insert.click()
  await expect(output).toHaveText('0')
  await term.fill('Beryl')
  await field.selectText()
  await insert.click()
  // Beryllium also starts with Beryl. Only the exact match is unique.
  await expect(output).toHaveText('検索に一致する位置が複数あります')
  await modal.getByLabel('照合方法').selectOption('exact')
  await field.selectText()
  await insert.click()
  const source = 'if_missing(lookup_row(table("people0000A"), "名前", "Beryl", offset(1), "exact", "unique").number(), 0)'
  await expect(field).toHaveValue(source)
  await expect(output).toHaveText('25')
  await button(modal, '確定').click()
  await expect(cells.first()).toHaveText('25')
  await button(form(page), '取り消し').click()
  await expect(cells.first()).toHaveText('')
  await button(form(page), 'やり直し').click()
  await expect(cells.first()).toHaveText('25')
  await save(page)
  const stored = (await snapshot(page, money.key)).body!
  expect(stored.schema_version).toBe(12)
  expect(tablesIn(stored)[1].body.rows[0].cols[0]).toMatchObject({ type: 'function_cell', formula: { language_version: 2, source } })
  await page.reload()
  await expect(cells.first()).toHaveText('25')
  await cells.first().dblclick()
  await expect(field).toHaveValue(source)
})

test('集計6種と逆順の矩形を確認し、現在列・現在行の直前までを動的に参照する', async ({ page, library: _library }) => {
  const { people, cells, modal, field, output, insert } = await setup(page)
  await start(page, cells.nth(4))
  await button(modal, '集計').click()
  await modal.getByLabel('参照する表').selectOption(people)
  await modal.getByRole('button', { name: /データ1行目・2列目.*24/ }).click()
  await modal.getByLabel('指定方法').selectOption('name')
  for (const [method, result] of Object.entries({ sum: '72', average: '24', min: '18', max: '30', count: '3', counta: '3' })) {
    await modal.getByLabel('集計方法').selectOption(method)
    await field.fill('')
    await insert.click()
    await expect(field).toHaveValue(`${method}(column(table("people0000A"), "年齢"))`)
    await expect(output).toHaveText(result)
  }
  await modal.getByLabel('集計範囲').selectOption('range')
  await modal.getByRole('button', { name: /データ3行目・3列目/ }).click()
  await modal.getByRole('button', { name: /データ1行目・1列目/ }).click()
  await field.fill('')
  await insert.click()
  await expect(field).toHaveValue('counta(range(table("people0000A"), 0, 0, 2, 2))')
  await expect(output).toHaveText('8')
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await replace(cells.nth(1), '30')
  await replace(cells.nth(3), '5')
  await start(page, cells.nth(4))
  await button(modal, '集計').click()
  await modal.getByRole('button', { name: /データ1行目・2列目/ }).click()
  await expect(insert).toBeDisabled()
  await expect(modal).toContainText('編集中のセルを含む')
  await modal.getByLabel('集計範囲').selectOption('above')
  await insert.click()
  await expect(field).toHaveValue('sum(range(self, 0, column_index(), row_index() - 1, column_index()))')
  await expect(output).toHaveText('30')
  await modal.getByLabel('集計範囲').selectOption('left')
  await field.selectText()
  await insert.click()
  await expect(field).toHaveValue('sum(range(self, row_index(), 0, row_index(), column_index() - 1))')
  await expect(output).toHaveText('5')
  await field.press('Control+Enter')
  await expect(cells.nth(4)).toHaveText('5')
})

test('狭い画面でページをまたいで範囲を選び、番号を修正し、選び直す', async ({ page, library: _library }) => {
  const { people, cells, modal, field, insert } = await setup(page, true)
  await start(page, cells.first())
  await page.setViewportSize({ width: 360, height: 640 })
  await button(modal, '集計').press('Enter')
  await modal.getByLabel('参照する表').selectOption(people)
  await modal.getByLabel('集計範囲').selectOption('range')
  await expect(modal.locator('.formula-slots button')).toHaveCount(80)
  await modal.getByRole('button', { name: /データ1行目・2列目/ }).click()
  await button(modal, '次へ').click()
  await modal.getByRole('button', { name: /データ27行目・3列目/ }).click()
  await expect(modal.locator('.formula-reference code')).toHaveText('sum(range(table("people0000A"), 0, 1, 26, 2))')
  await modal.getByLabel('終点の行番号').fill('2')
  await modal.getByLabel('終点の列番号').fill('1')
  await insert.click()
  await expect(field).toHaveValue('sum(range(table("people0000A"), 0, 1, 2, 1))')
  await button(modal, '選び直す').click()
  await expect(insert).toBeDisabled()
  await button(modal, '条件検索').click()
  await expect(modal.getByLabel('参照する表')).toHaveValue(people)
  expect(await modal.locator('.window-widget__body').evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true)
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await expect(cells.first()).toHaveText('')
})
