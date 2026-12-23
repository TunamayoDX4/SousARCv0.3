import { expect, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import type { EditableBody } from '../../src/reader/types.ts'
import { button } from './auth-helpers.ts'
import { edit, editPath, entry, form, life, money, snapshot, test, tree } from './editor-library.ts'
import { displayNumber, exportId, nodeKey, replaceBody, seedReferences, sourceText } from './reference-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1230, height: 880 } })

const dialog = (page: Page) => page.locator('dialog.reference-dialog')
const editor = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const toolbar = (page: Page) => form(page).getByRole('toolbar', { name: '本文の書式' })
const tab = (page: Page) => form(page).getByRole('tab', { name: '参照', exact: true })

async function start(page: Page) {
  const anchor = nodeKey()
  await replaceBody(page, money.key, {
    schema_version: 10,
    'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '原稿' },
      children: [{ type: 'section', anchor, heading: { level: 2, title: '草稿の見出し' }, children: [
        { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: 'ここから物語が始まる。' }] },
      ] }] },
  })
  await entry(tree(page), money.title).dblclick()
  await edit(page, '基本')
  await editor(page).getByText('ここから物語が始まる。').click()
  await tab(page).click()
  return anchor
}

async function save(page: Page) {
  const saved = page.waitForResponse(r => new URL(r.url()).pathname === editPath(money.key) && r.request().method() === 'POST')
  await button(form(page), '保存').click()
  expect((await saved).status()).toBe(200)
  await expect(button(form(page), '保存')).toBeDisabled()
  return (await snapshot(page, money.key)).body!
}

async function selectSource(page: Page, action: string, after?: string) {
  await tab(page).click()
  const command = button(toolbar(page), action)
  if (after) {
    // Give Chromium a separate pointer move before the click opens the modal.
    // A single click can hide a selectionchange until focus leaves the editor.
    await command.hover()
    await expect(editor(page)).toBeFocused()
    await expect(toolbar(page).getByRole('group', { name: after + 'を選択中' })).toBeVisible()
  }
  await command.click()
  const modal = dialog(page)
  await modal.getByRole('searchbox', { name: 'リンク先を検索' }).fill(life.title)
  await modal.getByRole('button', { name: new RegExp(life.title) }).click()
  return modal
}

test('輸出の追加・改名・解除と本文の保持を保存ごとに確認する', async ({ page, library: _ }) => {
  const anchor = await start(page)
  const modal = dialog(page)
  await button(toolbar(page), '輸出').click()
  await modal.getByLabel('表示名').fill('草稿')
  await modal.getByLabel('対象の種類').selectOption('section')
  await modal.getByRole('combobox', { name: '見出し', exact: true }).selectOption(anchor)
  await expect(modal.locator('.reference-preview')).toContainText('ここから物語が始まる。')
  await button(modal, '輸出を保存').click()
  const saved = await save(page)
  expect(saved.schema_version).toBe(11)
  const definition = saved.metadata!.exports![0]
  expect(definition).toMatchObject({ name: '草稿', target: { kind: 'section', key: anchor } })
  await tab(page).click()
  await button(toolbar(page), '輸出一覧').click()
  await modal.getByLabel('表示名').fill('公開用の草稿')
  await button(modal, '変更を確定').click()
  expect((await save(page)).metadata?.exports).toEqual([{ ...definition, name: '公開用の草稿' }])
  await tab(page).click()
  await button(toolbar(page), '輸出一覧').click()
  await button(modal, '輸出を解除').click()
  await button(modal, '解除する').click()
  const removed = await save(page)
  expect(removed.metadata?.exports ?? []).toEqual([])
  expect(removed['doc-root']).toEqual(saved['doc-root'])
  expect(removed.schema_version).toBe(11)
})

test('輸出のプレビューで範囲外の表を使う式と節内の輸入を表示する', async ({ page, library: _ }) => {
  await seedReferences(page, life.key, false)
  const fixture = new URL('../../../crates/ssdf/tests/fixtures/reference-cost.json', import.meta.url)
  const body: EditableBody = JSON.parse(await readFile(fixture, 'utf8'))
  const port = body['doc-root'].children[0]
  if (port.type !== 'section') throw new Error('expected a section')
  port.children.push({ type: 'block_reference', key: nodeKey(),
    ref: { kind: 'import', document: life.key, export_id: exportId } })
  await replaceBody(page, money.key, body)
  await entry(tree(page), money.title).dblclick()
  await edit(page, '基本')
  await editor(page).getByText('隊長は青葉').click()
  await tab(page).click()
  await button(toolbar(page), '輸出').click()
  const modal = dialog(page)
  const preview = modal.locator('.reference-preview')
  await modal.getByLabel('対象の種類').selectOption('table')
  await modal.getByRole('combobox', { name: '表', exact: true }).selectOption('total00000A')
  await expect(preview.getByRole('cell')).toHaveText('49')
  await expect(preview).not.toContainText('隊長は青葉')
  await modal.getByLabel('対象の種類').selectOption('section')
  await modal.getByRole('combobox', { name: '見出し', exact: true }).selectOption(port.anchor)
  await expect(preview.locator('[data-reference="import"]')).toContainText(sourceText)
  await button(modal, 'キャンセル').click()
  await expect(button(form(page), '保存')).toBeDisabled()
})

test('未保存の見出しで目次をプレビューし、キャンセルと1回の取り消しを試す', async ({ page, library: _ }) => {
  await start(page)
  await editor(page).getByRole('heading', { name: '草稿の見出し' }).click()
  await page.keyboard.press('End')
  await page.keyboard.insertText('（編集中）')
  await editor(page).getByText('ここから物語が始まる。').click()
  const modal = dialog(page)
  for (const action of ['キャンセル', '挿入']) {
    await button(toolbar(page), '目次').click()
    await expect(modal.getByRole('button', { name: '草稿の見出し（編集中）' })).toBeVisible()
    await button(modal, action).click()
    await expect(modal).toBeHidden()
    await expect(editor(page).locator('[data-reference="index"]')).toHaveCount(action === '挿入' ? 1 : 0)
  }
  await page.keyboard.press('Control+z')
  await expect(editor(page).locator('[data-reference="index"]')).toHaveCount(0)
  await expect(editor(page)).toContainText('草稿の見出し（編集中）')
  expect((await save(page)).schema_version).toBe(10)
})

test('輸入・取寄・スニペットを原文から選び、保存後に変更と解除を行う', async ({ page, library: _ }) => {
  const { table } = await seedReferences(page, life.key, false)
  await start(page)
  const modal = await selectSource(page, '輸入')
  await modal.getByLabel('輸出定義').selectOption(exportId)
  await expect(modal.locator('.reference-preview')).toContainText(sourceText)
  await button(modal, '挿入').click()
  await expect(editor(page).locator('[data-reference="import"]')).toContainText(sourceText)
  await selectSource(page, '取寄', '輸入')
  await modal.getByLabel('対象の種類').selectOption('table')
  await modal.getByRole('combobox', { name: '表', exact: true }).selectOption(table)
  await expect(modal.locator('.reference-preview')).toContainText(displayNumber)
  await button(modal, '挿入').click()
  await selectSource(page, 'スニペット', '取寄')
  await modal.getByLabel('抜粋方法').selectOption('sections')
  await modal.getByLabel('見出しの検索語').fill('該当なし')
  await expect(modal).toContainText('条件に合う見出しがありません')
  await expect(button(modal, '挿入')).toBeDisabled()
  await modal.getByLabel('見出しの検索語').fill('人物 港')
  await expect(modal.locator('.reference-preview')).toContainText(sourceText)
  await button(modal, '挿入').click()
  const saved = await save(page)
  expect(saved.schema_version).toBe(11)
  expect(JSON.stringify(saved)).not.toContain(sourceText)
  const section = saved['doc-root'].children[0]
  if (section.type !== 'section') throw new Error('expected a section')
  expect(section.children.slice(1).map(block => block.type === 'block_reference' && block.ref.kind))
    .toEqual(['import', 'retrieve', 'snippet'])
  const key = section.children[3]
  await button(editor(page), 'スニペットを選択').click()
  await tab(page).click()
  await expect(toolbar(page).getByRole('group', { name: 'スニペットを選択中' })).toBeVisible()
  await button(toolbar(page), '変更').click()
  await modal.getByLabel('行数').fill('5')
  await button(modal, '変更を確定').click()
  const next = await save(page)
  const updated = next['doc-root'].children[0]
  if (updated.type !== 'section') throw new Error('expected a section')
  expect(updated.children[3]).toMatchObject({ ...key, ref: { kind: 'snippet', lines: 5 } })
  await button(editor(page), '輸入を選択').click()
  await tab(page).click()
  await button(toolbar(page), '解除').click()
  await button(modal, '解除する').click()
  const removed = await save(page)
  expect(JSON.stringify(removed)).not.toContain(exportId)
  expect(JSON.stringify(removed)).not.toContain(sourceText)
})

test('連続した参照の描画後も選択を保ち、見出しを選び直すとその直下に挿入する', async ({ page, library: _ }) => {
  await start(page)
  const modal = dialog(page)
  const index = button(toolbar(page), '目次')
  const blocks = editor(page).locator('[data-reference="index"]')
  for (let i = 0; i < 2; i++) {
    await index.click()
    await button(modal, '挿入').click()
    await blocks.nth(i).scrollIntoViewIfNeeded()
    await expect(blocks.nth(i)).toContainText('草稿の見出し')
  }
  await tab(page).click()
  await index.hover()
  await expect(editor(page)).toBeFocused()
  expect(await blocks.nth(1).evaluate(node => document.getSelection()?.containsNode(node))).toBe(true)
  await expect(toolbar(page).getByRole('group', { name: '目次を選択中' })).toBeVisible()

  await editor(page).getByRole('heading', { name: '原稿', exact: true }).click()
  await page.keyboard.press('Home')
  await index.click()
  await expect(modal).toContainText('…原稿')
  await button(modal, '挿入').click()
  const saved = await save(page)
  expect(saved['doc-root'].children).toMatchObject([
    { type: 'block_reference', ref: { kind: 'index' } },
    { type: 'section', children: [{ type: 'paragraph' }, { type: 'block_reference' }, { type: 'block_reference' }] },
  ])
})
