import { expect, type Locator, type Page } from '@playwright/test'
import { randomBytes, randomUUID } from 'node:crypto'
import { tablesIn } from '../../src/functions/values.ts'
import type { EditableBody, TableCell, TableNode } from '../../src/reader/types.ts'
import { button } from './auth-helpers.ts'
import { saveImageDocument, seedImageDocument } from './document-resource-fixture.ts'
import {
  article, book, confirmPage, edit, editPath, entry, form, money, openChildPageDialog, pageTitle,
  postDocument, snapshot, test, tree,
} from './editor-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1024, height: 640 } })

const key = () => randomBytes(8).toString('base64url')
const tableTab = (page: Page, name: string) => form(page).getByRole('tab', { name, exact: true })
const body = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const dialog = (page: Page) => page.locator('dialog.formula-window')
const expression = (page: Page) => dialog(page).getByRole('textbox', { name: '式', exact: true })
const target = (page: Page) => body(page).getByRole('table').nth(1).locator('td').first()

function cell(text: string, bold = false): TableCell<true> {
  const node = { type: 'text' as const, text, key: key() }
  return { type: 'table_cell', key: key(), children: !text ? [] : bold ? [{ type: 'strong', key: key(), children: [node] }] : [node] }
}

function table(id: string, display_name: string, cells: TableCell<true>[][]): TableNode<true> {
  return { type: 'table', header: { metadata: { key: key(), id, display_name }, settings: { header_position: 'first_row' } },
    body: { rows: cells.map(cols => ({ type: 'table_row', key: key(), cols })) } }
}

async function setup(page: Page) {
  const { body: original, revision } = await snapshot(page, money.key)
  const people = table('people', '人物', [[cell('名前'), cell('年齢')], [cell('Beryl'), cell('24', true)]])
  const old = cell('置換前', true)
  const totals = table('totals', '集計', [[cell('倍'), cell('予備')], [old, cell('')]])
  const content: EditableBody = { schema_version: 10, 'doc-root': { ...original!['doc-root'], children: [people, totals] } }
  expect(await postDocument(page, editPath(money.key), 'update', {
    request_id: randomUUID(), base_revision: revision, body: content,
  })).toBe(200)
  await entry(tree(page), money.title).dblclick()
  await expect(article(page, money.title).getByRole('table')).toHaveCount(2)
  await edit(page, '基本')
  await expect(target(page).locator('strong')).toHaveText('置換前')
  return { people: people.header.metadata.key, totals: totals.header.metadata.key, old }
}

async function save(page: Page, key = money.key) {
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === editPath(key) && r.request().method() === 'POST'),
    button(form(page), '保存').click(),
  ])
  expect(response.status()).toBe(200)
  await expect(button(form(page), '保存')).toBeDisabled()
}

async function start(page: Page, cell: Locator) {
  await cell.click()
  await tableTab(page, '関数').click()
  await button(form(page), '関数セルに切り替え').click()
  await expect(expression(page)).toBeFocused()
}

async function replace(cell: Locator, text: string) {
  await cell.click()
  await cell.evaluate(element => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const selection = getSelection()!
    selection.removeAllRanges()
    selection.addRange(range)
  })
  await cell.page().keyboard.insertText(text)
  await expect(cell).toHaveText(text)
}

test('新規ページで左隣を参照し、結合を取り消して式を保存する', async ({ page, library: _library }) => {
  const title = '基準値と倍数'
  await pageTitle(await openChildPageDialog(page)).fill(title)
  const { entry } = await confirmPage(page, title)
  expect((await snapshot(page, entry.key)).body?.schema_version).toBe(10)
  const editor = form(page), modal = dialog(page)
  await body(page).locator('p').first().click()
  await tableTab(page, '挿入').click()
  await button(editor, '表を挿入').click()
  const values = body(page).getByRole('table').locator('td')
  await values.first().click()
  await page.keyboard.insertText('24')
  await start(page, values.last())
  await modal.getByRole('button', { name: /データ1行目・1列目.*24/ }).click()
  await modal.getByLabel('指定方法').selectOption('offset')
  await modal.getByLabel('取り出し方').selectOption('number')
  await button(modal, '式に挿入').click()
  await page.keyboard.insertText(' * 2')
  const source = 'cell_offset(0, -1).number() * 2'
  await expect(expression(page)).toHaveValue(source)
  await button(modal, '確定').click()
  await expect(values).toHaveText(['24', '48'])
  await tableTab(page, 'テーブル編集').click()
  await values.first().click()
  await values.last().click({ modifiers: ['Shift'] })
  await button(editor, 'セルを結合').click()
  await expect(editor).toContainText('関数セル1件の式を含みます')
  await button(editor, '結合する').click()
  await expect(values).toHaveText(['24'])
  await button(editor, '取り消し').click()
  await expect(values).toHaveText(['24', '48'])
  await start(page, values.first())
  await expression(page).fill('6 * 4')
  await button(modal, '内容を置き換えて確定').click()
  await tableTab(page, 'テーブル編集').click()
  await editor.getByLabel('ヘッダの位置').selectOption('first_column')
  await expect(editor.getByRole('alert')).toContainText('関数セルはヘッダにできません')
  await expect(editor.getByLabel('ヘッダの位置')).toHaveValue('first_row')
  await save(page, entry.key)
  await page.reload()
  await expect(values).toHaveText(['24', '48'])
  await values.last().dblclick()
  await expect(expression(page)).toHaveValue(source)
})

test('関数セルのやり直し後も元の式を開き、セル内の改行・画像入力と重複する見出し名を防ぐ', async ({ page, library: _library }) => {
  const { people } = await setup(page)
  const cell = target(page), modal = dialog(page), input = expression(page)
  const editor = form(page)
  await replace(body(page).getByRole('table').first().locator('th').first(), '年齢')
  await start(page, cell)
  await modal.getByLabel('参照する表').selectOption(people)
  await modal.getByRole('button', { name: /データ1行目・2列目.*24/ }).click()
  await modal.getByLabel('指定方法').selectOption('name')
  await expect(button(modal, '式に挿入')).toBeDisabled()
  await modal.getByLabel('指定方法').selectOption('index')
  await expect(button(modal, '式に挿入')).toBeEnabled()
  await input.fill('1 + 2')
  await button(modal, '内容を置き換えて確定').click()
  await expect(cell).toHaveText('3')
  await page.keyboard.press('Control+z')
  await expect(cell).toHaveText('置換前')
  await page.keyboard.press('Control+y')
  await expect(cell).toHaveText('3')
  await page.keyboard.press('Enter')
  await expect(input).toHaveValue('1 + 2')
  await input.fill('3 + 4')
  await button(modal, '確定').click()
  await page.keyboard.press('Control+z')
  await page.keyboard.press('Control+y')
  await page.keyboard.press('Enter')
  await expect(input).toHaveValue('3 + 4')
  await page.keyboard.press('Escape')
  await page.keyboard.press('End')
  await page.keyboard.press('Alt+Enter')
  await tableTab(page, '挿入').click()
  await expect(button(editor, '画像')).toBeDisabled()
  await expect(body(page).getByRole('table').nth(1).locator('td')).toHaveText(['7', ''])
  await save(page)
  await page.reload()
  await expect(cell).toHaveText('7')
})

test('関数セルを別表の見出し名で参照し、下書き・保存・閲覧で式を復元する', async ({ page, library: _library }) => {
  const errors: string[] = []
  page.on('pageerror', error => errors.push(error.message))
  const { people, old } = await setup(page)
  const editor = form(page)
  const cell = target(page)
  const modal = dialog(page)
  const input = expression(page)
  const output = modal.locator('.formula-output').last()
  await body(page).getByRole('table').first().locator('th').first().click()
  await tableTab(page, '関数').click()
  await expect(button(editor, '関数セルに切り替え')).toBeDisabled()
  await start(page, cell)
  await input.fill('cell_ref(self, 0, 0).text()')
  await expect(output).toContainText('循環')
  await expect(button(modal, '内容を置き換えて確定')).toBeDisabled()
  await page.keyboard.press('Escape')
  await expect(modal).toBeHidden()
  await expect(cell.locator('strong')).toHaveText('置換前')
  await expect(button(editor, '取り消し')).toBeDisabled()

  await start(page, cell)
  await modal.getByLabel('参照する表').selectOption(people)
  await modal.getByRole('button', { name: /データ1行目・2列目.*24/ }).click()
  await modal.getByLabel('指定方法').selectOption('name')
  await modal.getByLabel('取り出し方').selectOption('number')
  await button(modal, '式に挿入').click()
  const ref = `cell_ref(table("${people}"), 0, "年齢").number()`
  await expect(input).toHaveValue(ref)
  await page.keyboard.insertText(' * 2  ')
  const source = ref + ' * 2  '
  await expect(output).toHaveText('48')
  await expect(modal.locator('.formula-output strong')).toHaveText('置換前')
  await button(modal, '内容を置き換えて確定').click()
  await expect(cell).toHaveText('48')
  await button(editor, '取り消し').click()
  await expect(cell.locator('strong')).toHaveText('置換前')
  await button(editor, 'やり直し').click()
  await expect(cell).toHaveText('48')
  await expect(editor.locator('footer')).toContainText('端末に下書き保存済み')
  await page.reload()
  await expect(cell).toHaveText('48')
  await cell.dblclick()
  await expect(input).toHaveValue(source)
  await button(modal, 'キャンセル').click()
  await save(page)
  const saved = (await snapshot(page, money.key)).body!
  expect(saved.schema_version).toBe(10)
  const second = saved['doc-root'].children[1] as TableNode<true>
  expect(second.body.rows[1].cols[0]).toEqual({ type: 'function_cell', key: old.key, formula: { language_version: 1, source } })
  const age = body(page).getByRole('table').first().locator('td').last()
  await replace(age, '25')
  await expect(cell).toHaveText('50')
  await body(page).getByRole('table').first().locator('td').first().click({ button: 'right' })
  await page.getByRole('menuitem', { name: '表の詳細設定', exact: true }).click()
  const settings = page.getByRole('dialog', { name: '表の詳細設定', exact: true })
  await settings.getByRole('textbox', { name: /^(?:表\s*)?ID/ }).fill('new_people')
  await settings.getByRole('textbox', { name: /^表示名/ }).fill('人物一覧')
  await button(settings, '適用').click()
  await expect(cell).toHaveText('50')
  await save(page)
  await button(editor, '閲覧に戻る').click()
  const reader = article(page, money.title)
  await expect(reader.getByRole('table').nth(1).locator('td').first()).toHaveText('50')
  await page.reload()
  await expect(reader.getByRole('table').nth(1).locator('td').first()).toHaveText('50')
  await edit(page, '基本')
  await cell.click()
  await tableTab(page, '関数').click()
  await button(editor, '式を編集').click()
  await expect(input).toHaveValue(source)
  await input.fill('  "未実行" + "の文字"  ')
  await expect(output).toContainText('計算には数値が必要です')
  await expect(button(modal, '確定')).toBeDisabled()
  await input.fill('  "未実行の文字"  ')
  await expect(output).toHaveText('未実行の文字')
  await button(modal, '確定').click()
  await expect(cell).toHaveText('未実行の文字')
  await button(editor, '通常セルに戻す').click()
  await expect(cell).toHaveJSProperty('textContent', '  "未実行の文字"  ')
  await button(editor, '取り消し').click()
  await expect(cell).toHaveText('未実行の文字')
  expect(errors).toEqual([])
})

test('関数セルは表示内容だけをコピーし、貼り付けや削除で式が消える場合は確認する', async ({ page, library }) => {
  const { people } = await setup(page)
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  const editor = form(page), cell = target(page), modal = dialog(page)
  await start(page, cell)
  await page.setViewportSize({ width: 390, height: 740 })
  await modal.getByLabel('参照する表').selectOption(people)
  await modal.getByRole('button', { name: /データ1行目・2列目.*24/ }).click()
  await button(modal, '式に挿入').click()
  await expect(modal.locator('.formula-output').last().locator('strong')).toHaveText('24')
  await button(modal, '内容を置き換えて確定').click()
  await page.setViewportSize({ width: 1024, height: 640 })
  await expect(cell.locator('strong')).toHaveText('24')
  await cell.click()
  await page.keyboard.press('Control+c')
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('24')
  const html = await page.evaluate(async () => (await (await navigator.clipboard.read())[0].getType('text/html')).text())
  expect(html).toContain('<strong')
  expect(html).not.toMatch(/cell_ref|function_cell|function-value|formula/)
  const other = body(page).getByRole('table').nth(1).locator('td').last()
  await other.click()
  await page.keyboard.press('Control+v')
  await expect(other.locator('strong')).toHaveText('24')
  await expect(other.locator('.function-value')).toHaveCount(0)

  const messages: string[] = []
  const accept = (yes: boolean) => page.once('dialog', async d => {
    messages.push(d.message())
    if (yes) await d.accept()
    else await d.dismiss()
  })
  await cell.click()
  await page.evaluate(() => navigator.clipboard.writeText('=1+2'))
  accept(false)
  await page.keyboard.press('Control+v')
  await expect.poll(() => messages.length).toBe(1)
  expect(messages[0]).toMatch(/関数セル1件.*貼り付け/)
  await expect(cell.locator('.function-value strong')).toHaveText('24')
  accept(true)
  await page.keyboard.press('Control+v')
  await expect(cell).toHaveText('=1+2')
  await expect(cell.locator('.function-value')).toHaveCount(0)
  await button(editor, '取り消し').click()
  await expect(cell.locator('.function-value strong')).toHaveText('24')
  await cell.click()
  accept(true)
  await page.keyboard.press('Delete')
  await expect(cell).toHaveText('')
  await expect(cell.locator('.function-value')).toHaveCount(0)
  await button(editor, '取り消し').click()
  await expect(cell.locator('.function-value strong')).toHaveText('24')
  expect(messages).toHaveLength(3)
})

test('折りたたみ内の表からリンク・ルビ・画像を参照し、保存時の画像は元の1件だけにする', async ({ page, library }) => {
  const seeded = await seedImageDocument(page, library.url, 1024)
  const [sourceTable] = tablesIn(seeded.body)
  const left = sourceTable.body.rows[1].cols[0]
  expect(left.type).toBe('table_cell')
  if (left.type !== 'table_cell') throw Error('missing cell')
  left.children[0] = { type: 'link', key: key(), href: 'https://example.invalid/', children: [
    { type: 'ruby', key: key(), reading: 'つき', children: [{ type: 'text', key: key(), text: '月' }] },
  ] }
  const saved = await saveImageDocument(page, library.url, seeded.body, seeded.saved)
  await page.reload()
  await entry(tree(page), saved.entry.title).dblclick()
  await expect(article(page, saved.entry.title).getByRole('table')).toHaveCount(1)
  await edit(page, '基本')
  const cells = body(page).getByRole('table').locator('td')
  await start(page, cells.first())
  await expression(page).fill('123')
  await expect(dialog(page).locator('.formula-output img[alt="セル図"]')).toHaveCount(1)
  await button(dialog(page), '内容を置き換えて確定').click()
  await expect(cells.first()).toHaveText('123')
  await button(form(page), '取り消し').click()
  await expect(cells.first().locator('.editor-inline-image')).toHaveCount(1)
  await start(page, cells.last())
  await expression(page).fill('cell_offset(0, -1).number()')
  await expect(dialog(page).locator('.formula-error')).toContainText('数値に変換できません')
  await expression(page).fill('cell_offset(0, -1).inner()')
  async function checkProjection(container: Locator) {
    await expect(container.locator('a[href="https://example.invalid/"] ruby rt')).toHaveText('つき')
    await expect(container.locator('img[alt="セル図"]')).toHaveJSProperty('complete', true)
    await expect(container.locator('img[alt="セル図"]')).toHaveJSProperty('naturalWidth', 2)
  }
  await checkProjection(dialog(page).locator('.formula-output'))
  await button(dialog(page), '確定').click()
  await checkProjection(cells.last())
  await save(page, saved.entry.key)
  const [stored] = tablesIn((await snapshot(page, saved.entry.key)).body!)
  expect(stored.body.rows[1].cols[0]).toEqual(left)
  expect(stored.body.rows[1].cols[1].type).toBe('function_cell')
  expect(JSON.stringify(stored).match(/"inline_image"/g)).toHaveLength(1)
  await button(form(page), '閲覧に戻る').click()
  await checkProjection(article(page, saved.entry.title).getByRole('table').locator('td').last())
})

test('参照先が壊れた既存の式は保存後も残り、元の数値を直すと再計算される', async ({ page, library: _library }) => {
  const { people } = await setup(page)
  const cell = target(page)
  const age = body(page).getByRole('table').first().locator('td').last()
  await start(page, cell)
  const source = `cell_ref(table("${people}"), 0, 1).number() / 2`
  await expression(page).fill(source)
  await button(dialog(page), '内容を置き換えて確定').click()
  await expect(cell).toHaveText('12')
  await replace(age, '24歳')
  await expect(cell).toContainText('数値に変換できません')
  await save(page)
  await button(form(page), '閲覧に戻る').click()
  await expect(article(page, money.title).getByRole('table').nth(1).locator('td').first()).toContainText('数値に変換できません')
  await edit(page, '基本')
  await cell.click()
  await page.keyboard.press('Enter')
  await expect(expression(page)).toHaveValue(source)
  await page.keyboard.press('Escape')
  await replace(age, '14')
  await expect(cell).toHaveText('7')
})

for (const engine of ['firefox', 'webkit'] as const) {
  test(`${engine} で関数セルをキーボードで確定し、閲覧・再編集する`, async ({ page, library, playwright }) => {
    // The registration fixture creates a passkey in Chromium. Exercise the actual editor in each engine.
    const browser = await playwright[engine].launch()
    try {
      const context = await browser.newContext({ ignoreHTTPSErrors: true })
      await context.addCookies(await page.context().cookies())
      const tab = await context.newPage()
      await tab.goto(library.url)
      await expect(article(tab, book.title)).toHaveAttribute('aria-busy', 'false')
      const { people } = await setup(tab)
      await start(tab, target(tab))
      const source = `cell_ref(table("${people}"), 0, 1).inner()`
      await expression(tab).fill(source)
      await expect(dialog(tab).locator('.formula-output').last().locator('strong')).toHaveText('24')
      await expression(tab).press('Control+Enter')
      await expect(target(tab).locator('.function-value strong')).toHaveText('24')
      await save(tab)
      await button(form(tab), '閲覧に戻る').click()
      const output = article(tab, money.title).getByRole('table').nth(1).locator('td').first()
      await expect(output.locator('strong')).toHaveText('24')
      await edit(tab, '基本')
      await target(tab).dblclick()
      await expect(expression(tab)).toHaveValue(source)
      await expression(tab).fill('"🌙日本" + 1')
      await button(dialog(tab), '7文字目を確認').click()
      expect(await expression(tab).evaluate((field: HTMLTextAreaElement) =>
        field.value.slice(field.selectionStart, field.selectionEnd))).toBe('+')
      await tab.keyboard.press('Escape')
      await expect(dialog(tab)).toBeHidden()
      await expect(target(tab).locator('strong')).toHaveText('24')
    } finally {
      await browser.close()
    }
  })
}
