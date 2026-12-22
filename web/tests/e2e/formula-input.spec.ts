import { expect, type Page } from '@playwright/test'
import { functionRegions, tablesIn } from '../../src/functions/values.ts'
import type { EditableBody } from '../../src/reader/types.ts'
import { button } from './auth-helpers.ts'
import { edit, entry, form, life, money, snapshot, test, tree } from './editor-library.ts'
import { body, dialog, expression, save, start, tableTab } from './formula-helpers.ts'
import { bodyFunctionFixture, exportId, nodeKey, replaceBody, seedDirectInputs } from './reference-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1160, height: 920 } })

const input = (page: Page) => page.getByRole('dialog', { name: '関数の外部入力', exact: true })
const preview = (page: Page) => dialog(page).locator('.formula-previews .formula-output').last()
const confirm = (page: Page) => button(dialog(page), '確定')
const cell = (page: Page) => body(page).locator('td').first()
const plusOne = 'selected().number() + 1'

async function open(page: Page) {
  const source = bodyFunctionFixture()
  source.metadata = { exports: [{ id: exportId, name: '合計年齢',
    target: { kind: 'result', region: 'region0000A', output: 'output0000A' } }] }
  const destination: EditableBody = { schema_version: 10, 'doc-root': {
    type: 'section', anchor: nodeKey(), heading: { level: 1, title: '第一章' }, children: [
      { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '記録は' }] },
      { type: 'table', header: { metadata: { key: nodeKey() }, settings: {} },
        body: { rows: [{ type: 'table_row', key: nodeKey(), cols: [{ type: 'table_cell', key: nodeKey(), children: [] }] }] } },
    ],
  } }
  await replaceBody(page, life.key, source)
  await replaceBody(page, money.key, destination)
  await entry(tree(page), money.title).dblclick()
  await edit(page, '基本')
}

async function choose(page: Page, kind: 'import' | 'retrieve') {
  await button(dialog(page), '外部入力を選ぶ').click()
  const picker = input(page)
  await picker.getByLabel('入力方法').selectOption(kind)
  await picker.getByRole('searchbox', { name: 'リンク先を検索' }).fill(life.title)
  await picker.getByRole('button', { name: new RegExp(life.title) }).click()
  return picker
}

async function accept(page: Page) {
  await button(input(page), 'この入力を使う').click()
  await expect(input(page)).toHaveCount(0)
}

async function insert(page: Page, block: boolean) {
  await body(page).getByText('記録は', { exact: true }).click()
  await page.keyboard.press('End')
  await tableTab(page, '関数').click()
  await button(form(page), block ? 'ブロック関数を挿入' : 'インライン関数を挿入').click()
}

test('外部入力のある関数セルと本文関数から再取得し、式や保存状態を変えずに再計算する', async ({ page, library: _ }) => {
  const { source, reader } = await seedDirectInputs(page)
  await entry(tree(page), money.title).dblclick()
  await edit(page, '基本')
  const total = body(page).locator('[data-output-key="output0000A"]')
  const refresh = button(form(page), '再取得')
  await expect(total).toHaveText('73')
  await expect(cell(page)).toHaveText('24')
  const table = source['doc-root'].children[2]
  if (table.type !== 'table') throw new Error('人物表')
  const age = table.body.rows[1].cols[1]
  if (age.type !== 'table_cell' || age.children[0].type !== 'strong' ||
    age.children[0].children[0].type !== 'text') throw new Error('年齢')
  const value = age.children[0].children[0]
  for (const [target, next] of [[cell(page), 25], [total, 26]] as const) {
    await target.click()
    await tableTab(page, '参照').click()
    await expect(refresh).toBeEnabled()
    value.text = String(next)
    await replaceBody(page, life.key, source)
    await refresh.click()
    await expect(cell(page)).toHaveText(String(next))
    await expect(total).toHaveText(String(next + 49))
    await expect(button(form(page), '保存')).toBeDisabled()
  }
  expect((await snapshot(page, money.key)).body).toEqual(reader)
})

test('輸出された合計を関数セルで計算し、式を保って実セルに変更・取り消し・解除する', async ({ page, library: _ }) => {
  await open(page)
  await start(page, cell(page))
  await expression(page).fill(plusOne)
  await expect(preview(page).locator('.formula-error')).toBeVisible()
  await expect(confirm(page)).toBeDisabled()
  const picker = await choose(page, 'import')
  await picker.getByLabel('輸出定義').selectOption(exportId)
  await expect(picker.locator('.reference-preview')).toContainText('72')
  await accept(page)
  await expect(preview(page)).toHaveText('73')
  await expression(page).fill('2')
  await expect(preview(page).locator('.formula-error')).toBeVisible()
  await expect(confirm(page)).toBeDisabled()
  await expression(page).fill(plusOne)
  await confirm(page).click()
  await expect(cell(page)).toHaveText('73')
  await save(page)
  const saved = (await snapshot(page, money.key)).body!
  expect(saved.schema_version).toBe(15)
  expect(tablesIn(saved)[0].body.rows[0].cols[0]).toMatchObject({ type: 'function_cell', formula: {
    language_version: 4, source: plusOne, input: { kind: 'import', document: life.key, export_id: exportId },
  } })
  await cell(page).dblclick()
  await button(dialog(page), '外部入力を選び直す').click()
  await picker.getByLabel('入力方法').selectOption('retrieve')
  await picker.getByLabel('対象の種類').selectOption('table')
  await picker.getByRole('combobox', { name: '表', exact: true }).selectOption('people0000A')
  await expect(picker).toContainText('ブロック関数でのみ')
  await expect(button(picker, 'この入力を使う')).toBeDisabled()
  await picker.getByLabel('対象の種類').selectOption('cell')
  await picker.getByRole('combobox', { name: '表', exact: true }).selectOption('people0000A')
  await picker.getByRole('button', { name: /^2行 2列/ }).click()
  await accept(page)
  await expect(expression(page)).toHaveValue(plusOne)
  await expect(preview(page)).toHaveText('25')
  await confirm(page).click()
  await expect(cell(page)).toHaveText('25')
  await button(form(page), '取り消し').click()
  await expect(cell(page)).toHaveText('73')
  await button(form(page), 'やり直し').click()
  await expect(cell(page)).toHaveText('25')
  await save(page)
  await page.reload()
  await expect(cell(page)).toHaveText('25')
  await cell(page).dblclick()
  await button(dialog(page), '入力を解除').click()
  await expect(preview(page).locator('.formula-error')).toBeVisible()
  await expect(confirm(page)).toBeDisabled()
  await expression(page).fill('2')
  await confirm(page).click()
  await save(page)
  const cleared = (await snapshot(page, money.key)).body!
  expect(cleared.schema_version).toBe(15)
  expect(tablesIn(cleared)[0].body.rows[0].cols[0]).toMatchObject({ formula: { source: '2', language_version: 1 } })
  expect(JSON.stringify(cleared)).not.toContain(life.key)
})

test('文中の範囲を取り寄せ、計算結果を保存せずに照合用の basis を保持する', async ({ page, library: _ }) => {
  await open(page)
  await insert(page, false)
  const picker = await choose(page, 'retrieve')
  await picker.getByLabel('対象の種類').selectOption('range')
  await picker.getByLabel('段落・通常セル').selectOption('Cell000009A')
  const text = picker.getByRole('textbox', { name: /原文（文字を選択）/ })
  await text.focus()
  await text.press('Home')
  await text.press('ArrowRight')
  for (let i = 0; i < 3; i++) await text.press('Shift+ArrowRight')
  await button(picker, '選択した文字範囲を採用').click()
  await accept(page)
  await expect(expression(page)).toHaveValue('selected().inner()')
  await expect(preview(page)).toHaveText('ery')
  await confirm(page).click()
  await save(page)
  const saved = (await snapshot(page, money.key)).body!
  expect(functionRegions(saved)[0].outputs[0]).toMatchObject({ kind: 'inline', formula: {
    language_version: 4, source: 'selected().inner()', input: { kind: 'retrieve', document: life.key,
      target: { kind: 'range', parent: 'Cell000009A', start: { offset: 1 }, end: { offset: 4 } },
      basis: expect.stringMatching(/^[a-f0-9]{64}$/) },
  } })
  expect(JSON.stringify(saved)).not.toContain('ery')
})

test('表全体はインラインで確定できず、ブロック関数で出力ごとに異なる外部入力を保存する', async ({ page, library: _ }) => {
  await open(page)
  await insert(page, false)
  const picker = await choose(page, 'retrieve')
  await picker.getByLabel('対象の種類').selectOption('table')
  await picker.getByRole('combobox', { name: '表', exact: true }).selectOption('people0000A')
  await expect(picker).toContainText('ブロック関数でのみ')
  await accept(page)
  await expect(preview(page)).toContainText('ブロック関数を選んでください')
  await expect(confirm(page)).toBeDisabled()
  await dialog(page).getByRole('combobox', { name: '配置', exact: true }).selectOption('block_function')
  await expect(preview(page).locator('table')).toContainText('Beryl')
  await dialog(page).getByLabel('出力名').fill('一覧')
  await button(dialog(page), '出力を追加').click()
  await dialog(page).getByLabel('出力名').fill('合計')
  await choose(page, 'import')
  await picker.getByLabel('輸出定義').selectOption(exportId)
  await picker.getByLabel('式に入れる値').selectOption('number')
  await accept(page)
  await expect(preview(page)).toHaveText('72')
  await confirm(page).click()
  await save(page)
  const stored = (await snapshot(page, money.key)).body!
  expect(functionRegions(stored)[0].outputs).toMatchObject([
    { name: '一覧', kind: 'blocks', formula: { source: 'selected().blocks()', input: {
      kind: 'retrieve', document: life.key, target: { kind: 'table', key: 'people0000A' },
    } } },
    { name: '合計', kind: 'number', formula: { source: 'selected().number()', input: {
      kind: 'import', document: life.key, export_id: exportId,
    } } },
  ])
  expect(JSON.stringify(stored)).not.toContain('Beryl')
})
