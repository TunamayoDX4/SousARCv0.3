import { expect, type Page } from '@playwright/test'
import { functionRegions, tablesIn } from '../../src/functions/values.ts'
import type { EditableBody } from '../../src/reader/types.ts'
import { button } from './auth-helpers.ts'
import { article, book, edit, entry, form, life, money, snapshot, test, tree } from './editor-library.ts'
import { body, dialog, expression, replace, save, start, tableTab } from './formula-helpers.ts'
import { bodyFunctionFixture as fixture, exportId, nodeKey, replaceBody, seedLinkedInputs } from './reference-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1160, height: 920 } })

const sum = 'sum(column(table("people0000A"), "年齢"))'
const list = 'list_of(column(table("people0000A"), "名前"))'
const reused = 'result("region0000A", "output0000A", "number")'
const preview = (page: Page) => dialog(page).locator('.formula-previews .formula-output').last()
const output = (page: Page, key: string) => body(page).locator('[data-output-key="' + key + '"]')
const confirm = (page: Page) => button(dialog(page), '確定')

async function open(page: Page, content: EditableBody) {
  await replaceBody(page, money.key, content)
  await entry(tree(page), money.title).dblclick()
  return article(page, money.title)
}

async function insert(page: Page, block = false) {
  await tableTab(page, '関数').click()
  await button(form(page), block ? 'ブロック関数を挿入' : 'インライン関数を挿入').click()
  await expect(expression(page)).toBeFocused()
  return dialog(page)
}

test('本文の文字列は計算せず、関数を明示的に挿入して取り消し・再適用・入力変更・再読込する', async ({ page, library: _ }) => {
  const data = fixture()
  const [people] = tablesIn(data)
  data.schema_version = 10
  data['doc-root'].children = [
    { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '1 + 2 合計は' }] }, people,
  ]
  const reader = await open(page, data)
  await expect(reader).toContainText('1 + 2 合計は')
  await edit(page, '基本')
  await body(page).getByText('1 + 2 合計は').click()
  await page.keyboard.press('End')
  const modal = await insert(page)
  await modal.getByLabel('領域名').fill('人物統計')
  await modal.getByLabel('出力名').fill('合計年齢')
  for (const source of ['row_index()', list]) {
    await expression(page).fill(source)
    await expect(preview(page).locator('.formula-error')).toBeVisible()
    await expect(confirm(page)).toBeDisabled()
  }
  await expression(page).fill(sum)
  await expect(preview(page)).toHaveText('72')
  await confirm(page).click()
  const atom = body(page).locator('span.body-function')
  await expect(atom).toHaveText('72')
  await button(form(page), '取り消し').click()
  await expect(atom).toHaveCount(0)
  await button(form(page), 'やり直し').click()
  await expect(atom).toHaveText('72')
  await replace(body(page).getByRole('table').locator('td').nth(1), '25')
  await expect(atom).toHaveText('73')
  await save(page)
  const stored = (await snapshot(page, money.key)).body!
  expect(stored.schema_version).toBe(14)
  expect(functionRegions(stored)).toMatchObject([{ type: 'inline_function', name: '人物統計',
    outputs: [{ name: '合計年齢', kind: 'number', formula: { language_version: 2, source: sum } }] }])
  await page.reload()
  await expect(atom).toHaveText('73')
  await atom.dblclick()
  await expect(expression(page)).toHaveValue(sum)
})

test('本文からセル、セルから本文へ依存し、改名・配置変更後もキーを保ち、循環を確定しない', async ({ page, library: _ }) => {
  const reader = await open(page, fixture())
  await expect(reader.locator('[data-anchor="output0000A"]')).toHaveText('72')
  await expect(reader.locator('[data-anchor="output0001A"]')).toHaveText('74')
  await expect(reader.locator('[data-anchor="output0002A"] li')).toHaveText(['Beryl', 'Mica', 'Beryllium'])
  await edit(page, '基本')
  const cell = body(page).getByRole('table').last().locator('td').first()
  await expect(cell).toHaveText('73')
  await output(page, 'output0000A').dblclick()
  await expect(dialog(page)).toContainText('この出力の利用箇所（1件）')
  const modal = dialog(page)
  await modal.getByLabel('領域名').fill('統計')
  await modal.getByLabel('出力名').fill('総和')
  await expression(page).fill('cell_ref(table("report0000A"), 0, 0).number()')
  await expect(preview(page).locator('.formula-error')).toHaveText('式の参照が循環しています')
  await expect(confirm(page)).toBeDisabled()
  await expression(page).fill(sum)
  await modal.getByRole('combobox', { name: '配置', exact: true }).selectOption('block_function')
  await expect(preview(page)).toHaveText('72')
  await confirm(page).click()
  await expect(body(page).locator('div.body-function')).toHaveCount(2)
  await button(form(page), '取り消し').click()
  await expect(body(page).locator('span.body-function')).toHaveText('72')
  await button(form(page), 'やり直し').click()
  await expect(body(page).locator('div.body-function.ProseMirror-selectednode')).toHaveText('72')
  await expect(cell).toHaveText('73')
  await replace(body(page).getByRole('table').first().locator('td').nth(1), '25')
  await expect(output(page, 'output0000A')).toHaveText('73')
  await expect(cell).toHaveText('74')
  await expect(output(page, 'output0001A')).toHaveText('75')
  await cell.dblclick()
  await expect(modal).toContainText('統計 › 総和')
  await expect(expression(page)).toHaveValue(reused + ' + 1')
  await button(modal, 'キャンセル').click()
  await save(page)
  expect(functionRegions((await snapshot(page, money.key)).body!)[0]).toMatchObject({
    type: 'block_function', key: 'region0000A', name: '統計', outputs: [{ key: 'output0000A', name: '総和' }],
  })
})

test('ブロックで複数の出力を追加・並べ替え、セルの候補から数値だけを取り込む', async ({ page, library: _ }) => {
  const data = fixture()
  data['doc-root'].children.splice(1, 1)
  const last = tablesIn(data).at(-1)!.body.rows[0].cols
  last[0] = { type: 'table_cell', key: nodeKey(), children: [] }
  await open(page, data)
  await edit(page, '基本')
  await body(page).getByText('です。', { exact: false }).first().click({ position: { x: 2, y: 3 } })
  await page.keyboard.press('End')
  const modal = await insert(page, true)
  await modal.getByLabel('領域名').fill('集計')
  await modal.getByLabel('出力名').fill('再掲')
  await button(modal, '出力を使う').click()
  await modal.getByLabel('使う出力').selectOption('output0000A')
  await expect(modal.getByLabel('使う出力').locator('option:checked')).toContainText('72')
  await button(modal, '式に挿入').click()
  await expect(expression(page)).toHaveValue(reused)
  await expect(preview(page)).toHaveText('72')
  await button(modal, '出力を追加').click()
  await modal.getByLabel('出力名').fill(' 再掲 ')
  await expect(modal).toContainText('出力名が重複')
  await expect(confirm(page)).toBeDisabled()
  await modal.getByLabel('出力名').fill('対象者')
  await expression(page).fill(list)
  await expect(preview(page).locator('li')).toHaveText(['Beryl', 'Mica', 'Beryllium'])
  await button(modal, '上へ').click()
  await confirm(page).click()
  const block = body(page).locator('div.body-function')
  await expect(block.locator('li')).toHaveCount(3)
  await expect(block.locator('[data-output-key]').last()).toHaveText('72')
  const cells = body(page).getByRole('table').last().locator('td')
  await start(page, cells.first())
  await button(modal, '出力を使う').click()
  const pick = modal.getByLabel('使う出力')
  await expect(pick.locator('option').filter({ hasText: '対象者' })).toBeDisabled()
  const key = await block.locator('[data-output-key]').last().getAttribute('data-output-key')
  await pick.selectOption(key!)
  await button(modal, '式に挿入').click()
  await expect(preview(page)).toHaveText('72')
  await confirm(page).click()
  await expect(cells.first()).toHaveText('72')
  await save(page)
  const saved = (await snapshot(page, money.key)).body!
  const region = functionRegions(saved)[1]
  expect(region.outputs.map(item => item.kind)).toEqual(['blocks', 'number'])
  expect(tablesIn(saved)[1].body.rows[0].cols[0]).toMatchObject({
    type: 'function_cell', formula: { language_version: 3, source: 'result("' + region.key + '", "' + key + '", "number")' },
  })
})

test('複数出力の指定した式を開き、箇条書きだけを輸出する', async ({ page, library: _ }) => {
  await open(page, fixture())
  await edit(page, '基本')
  const names = output(page, 'output0002A')
  await names.dblclick()
  await expect(expression(page)).toHaveValue(list)
  await button(dialog(page), 'キャンセル').click()
  await names.click()
  await tableTab(page, '参照').click()
  await button(form(page), '輸出').click()
  const modal = page.locator('dialog.reference-dialog')
  await modal.getByLabel('表示名').fill('登場人物')
  await expect(modal.getByLabel('対象の種類')).toHaveValue('result')
  await expect(button(modal, '輸出を保存')).toBeDisabled()
  await modal.getByRole('combobox', { name: '関数の出力', exact: true }).selectOption('output0002A')
  const preview = modal.locator('.reference-preview .reader-function-output')
  await expect(preview).toHaveCount(1)
  await expect(preview.locator('li')).toHaveText(['Beryl', 'Mica', 'Beryllium'])
  await button(modal, '輸出を保存').click()
  await save(page)
  const saved = (await snapshot(page, money.key)).body!
  expect(saved.metadata?.exports).toMatchObject([{ name: '登場人物',
    target: { kind: 'result', region: 'region0001A', output: 'output0002A' } }])
})

test('輸出した結果を本文と表の入力で共有し、外部入力を使う本文関数を試算・保存・失効させる', async ({ page, library: _ }) => {
  const { reader: draft } = await seedLinkedInputs(page)
  const source = fixture()
  source.metadata = { exports: [
    { id: '01900123-4567-7000-8000-000000000003', name: '合計', target: { kind: 'result', region: 'region0000A', output: 'output0000A' } },
    { id: exportId, name: '一覧', target: { kind: 'result', region: 'region0001A', output: 'output0002A' } },
  ] }
  await replaceBody(page, life.key, source)
  draft['doc-root'].children.push({ type: 'block_reference', key: nodeKey(),
    ref: { kind: 'import', document: life.key, export_id: exportId } })
  const reader = await open(page, draft)
  await expect(reader.locator('[data-anchor="inline0000A"]')).toHaveText('72')
  await expect(reader.getByRole('cell').last()).toHaveText('73')
  await expect(reader.locator('.reference-content li')).toHaveText(['Beryl', 'Mica', 'Beryllium'])
  await edit(page, '基本')
  await body(page).getByText('合計は', { exact: false }).first().click({ position: { x: 2, y: 4 } })
  await page.keyboard.press('End')
  await insert(page)
  await expression(page).fill('cell_ref(table("scores0000A"), 0, 1).number() + 1')
  await expect(preview(page)).toHaveText('74')
  await confirm(page).click()
  const atom = body(page).locator('span.body-function')
  await expect(atom).toHaveText('74')
  await save(page)
  await replaceBody(page, life.key, { ...source, metadata: { exports: [] } })
  await page.reload()
  await expect(atom.locator('.formula-error')).toBeVisible()
  await expect(body(page)).not.toContainText('74')
  await replaceBody(page, life.key, source)
  await page.reload()
  await expect(atom).toHaveText('74')
})

test('健全性検査から壊れた出力へ直接移動し、ほかの出力を保持して修正する', async ({ page, library: _ }) => {
  const data = fixture()
  const broken = functionRegions(data)[1].outputs[1]
  broken.formula.source = 'list_of(column(table("people0000A"), "旧列名"))'
  await replaceBody(page, money.key, data)
  await button(page, '参照の健全性').click()
  const modal = page.getByRole('dialog', { name: '参照の健全性' })
  const issue = modal.getByRole('listitem').filter({ hasText: broken.key })
  await expect(issue).toContainText('計算エラー')
  await button(issue, '問題箇所を編集').click()
  await expect(expression(page)).toHaveValue(broken.formula.source)
  await expression(page).fill(list)
  await confirm(page).click()
  await expect(output(page, 'output0001A')).toHaveText('74')
  await expect(output(page, 'output0002A').locator('li')).toHaveCount(3)
  await save(page)
})

test('別文書の関数から数値を文中に、箇条書きをブロックに輸入し、原稿には輸出IDのみを残す', async ({ page, library: _ }) => {
  const source = fixture()
  const otherId = '01900123-4567-7000-8000-000000000012'
  const brokenId = '01900123-4567-7000-8000-000000000013'
  const block = functionRegions(source)[1]
  block.outputs.push({
    key: 'output0003A', kind: 'blocks', name: '旧一覧',
    formula: { language_version: 3, source: 'list_of(column(table("people0000A"), "旧列名"))' },
  })
  source.metadata = { exports: [
    { id: exportId, name: '加算後', target: { kind: 'result', region: 'region0001A', output: 'output0001A' } },
    { id: otherId, name: '一覧', target: { kind: 'result', region: 'region0001A', output: 'output0002A' } },
    { id: brokenId, name: '旧一覧', target: { kind: 'result', region: block.key, output: 'output0003A' } },
  ] }
  await replaceBody(page, life.key, source)
  const root = fixture()['doc-root']
  root.children = [{ type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: '加算後は' }] }]
  await open(page, { schema_version: 10, 'doc-root': root })
  await edit(page, '基本')
  const modal = page.locator('dialog.reference-dialog')
  for (const [key, formName] of [[exportId, '文中の参照'], [otherId, 'ブロック参照']]) {
    await body(page).getByText('加算後は', { exact: false }).first().click({ position: { x: 2, y: 3 } })
    await page.keyboard.press('End')
    await tableTab(page, '参照').click()
    await button(form(page).getByRole('toolbar', { name: '本文の書式' }), '輸入').click()
    await modal.getByRole('searchbox', { name: 'リンク先を検索' }).fill(life.title)
    await modal.getByRole('button', { name: new RegExp(life.title) }).click()
    if (key === otherId) {
      await modal.getByLabel('輸出定義').selectOption(brokenId)
      const preview = modal.locator('.reference-preview[aria-live] .reference-content')
      await expect(preview).toContainText('計算できません')
      await expect(button(modal, '挿入')).toBeDisabled()
      await expect(preview).toHaveText('参照先の関数を計算できません')
    }
    await modal.getByLabel('輸出定義').selectOption(key)
    await expect(modal).toContainText(formName)
    await button(modal, '挿入').click()
    await expect(modal).toBeHidden()
  }
  await expect(body(page).locator('span.reference-view .reference-content')).toHaveText('74')
  await expect(body(page).locator('div.reference-view .reference-content li')).toHaveCount(3)
  await save(page)
  const stored = (await snapshot(page, money.key)).body!
  expect(stored.schema_version).toBe(13)
  expect(stored['doc-root'].children).toMatchObject([
    { type: 'paragraph', children: [{ type: 'text' }, { type: 'inline_reference', ref: { kind: 'import', export_id: exportId } }] },
    { type: 'block_reference', ref: { kind: 'import', export_id: otherId } },
  ])
  expect(JSON.stringify(stored)).not.toMatch(/output000|region000|Beryl|cell_ref/)
})

test('数値出力を文字列に変える試算で型違いと循環を区別し、保存後も利用側の式を保つ', async ({ page, library: _ }) => {
  await open(page, fixture())
  await edit(page, '基本')
  await output(page, 'output0000A').dblclick()
  const mismatch = '参照先の出力の型が一致しません'
  await expression(page).fill('cell_ref(table("report0000A"), 0, 0).text()')
  await expect(preview(page).locator('.formula-error')).toHaveText(mismatch)
  await expect(confirm(page)).toBeDisabled()
  await expression(page).fill('cell_ref(table("people0000A"), 0, 0).text()')
  await expect(preview(page)).toHaveText('Beryl')
  await confirm(page).click()
  const cell = body(page).getByRole('table').last().locator('td').first()
  await expect(cell).toContainText(mismatch)
  await expect(output(page, 'output0001A')).toContainText(mismatch)
  await save(page)
  await page.reload()
  await expect(output(page, 'output0000A')).toHaveText('Beryl')
  await expect(cell).toContainText(mismatch)
  await cell.dblclick()
  await expect(expression(page)).toHaveValue(reused + ' + 1')
  await button(dialog(page), 'キャンセル').click()
  await output(page, 'output0000A').dblclick()
  await expression(page).fill(sum)
  await expect(preview(page)).toHaveText('72')
  await confirm(page).click()
  await expect(cell).toHaveText('73')
  await expect(output(page, 'output0001A')).toHaveText('74')
})

test('未確定の式を残して別の出力を修正し、出力の削除を断っても再編集できる', async ({ page, library: _ }) => {
  await open(page, fixture())
  await edit(page, '基本')
  const first = output(page, 'output0001A'), second = output(page, 'output0002A')
  await second.dblclick()
  const modal = dialog(page)
  const select = modal.getByLabel('編集する出力')
  const readText = 'result("region0001A", "output0001A", "text")'
  await expression(page).fill(readText)
  await expect(preview(page).locator('.formula-error')).toContainText('型が一致しません')
  await select.selectOption('output0001A')
  await expression(page).fill('"試算"')
  await expect(preview(page)).toHaveText('試算')
  await expect(modal).toContainText('「対象者一覧」を選んで式を確認してください')
  await expect(confirm(page)).toBeDisabled()
  await select.selectOption('output0002A')
  await expect(expression(page)).toHaveValue(readText)
  await expect(preview(page)).toHaveText('試算')
  await confirm(page).click()
  await expect(first).toHaveText('試算')
  await expect(second).toHaveText('試算')

  await second.dblclick()
  await button(modal, '出力を削除').click()
  await expression(page).fill('40 + 2')
  await expect(preview(page)).toHaveText('42')
  const messages: string[] = []
  for (const accept of [false, true]) {
    page.once('dialog', async prompt => {
      messages.push(prompt.message())
      if (accept) await prompt.accept()
      else await prompt.dismiss()
    })
    await confirm(page).click()
    if (!accept) {
      await expect(expression(page)).toHaveValue('40 + 2')
      await expect(second).toHaveText('試算')
    }
  }
  expect(messages).toEqual([expect.stringContaining('本文関数の出力1件'), expect.stringContaining('本文関数の出力1件')])
  await expect(first).toHaveText('42')
  await expect(second).toHaveCount(0)
  await save(page)
  expect(functionRegions((await snapshot(page, money.key)).body!)[1].outputs).toMatchObject([
    { key: 'output0001A', kind: 'number', formula: { source: '40 + 2' } },
  ])
})

for (const engine of ['chromium', 'firefox', 'webkit'] as const) {
  test(`${engine} の本文関数で一覧の試算が終わってもキャンセルと確定が動かない`, async ({ page, library, playwright }) => {
    // The library fixture registers a passkey in Chromium. Use the same test account in each engine.
    const browser = await playwright[engine].launch()
    try {
      const tab = await browser.newPage({
        ignoreHTTPSErrors: true, storageState: await page.context().storageState(), viewport: { width: 1160, height: 920 },
      })
      await tab.goto(library.url)
      await expect(article(tab, book.title)).toHaveAttribute('aria-busy', 'false')
      await open(tab, fixture())
      await edit(tab, '基本')
      const names = output(tab, 'output0002A')
      await names.dblclick()
      const cancel = button(dialog(tab), 'キャンセル')
      const positions = async () => {
        await cancel.hover()
        return Promise.all([cancel, confirm(tab)].map(control => control.boundingBox()))
      }
      await expression(tab).fill('')
      await expect(preview(tab)).toHaveText('式を入力してください。')
      const empty = await positions()
      await expression(tab).fill(list)
      await expect(preview(tab).locator('li')).toHaveCount(3)
      await expect(dialog(tab)).toContainText('すべての出力を確認しました')
      expect(await positions()).toEqual(empty)
      await cancel.click()
      await expect(dialog(tab)).toBeHidden()
      await expect(names.locator('li')).toHaveCount(3)
    } finally {
      await browser.close()
    }
  })
}
