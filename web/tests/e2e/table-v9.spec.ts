import { expect, type Locator, type Page } from '@playwright/test'
import { randomBytes, randomUUID } from 'node:crypto'
import type { AccountImage } from '../../src/images/types.ts'
import type { EditableBody, TableMetadata, TableNode } from '../../src/reader/types.ts'
import { button, chooseAccountAction } from './auth-helpers.ts'
import {
  article, book, confirmPage, edit, editPath, entry, form, openChildPageDialog, owner, pageTitle,
  postDocument, snapshot, test, tree,
} from './editor-library.ts'

// Use the registered owner and isolated authority/storage supplied by editor-library.
test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1280, height: 840 } })

const bodyEditor = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true })
const menu = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true })
const key = () => randomBytes(8).toString('base64url')

async function create(page: Page, title: string) {
  const creation = await openChildPageDialog(page)
  await pageTitle(creation).fill(title)
  return (await confirmPage(page, title)).entry
}

async function insertTable(page: Page) {
  const body = bodyEditor(page)
  await body.locator('p').first().click()
  await form(page).getByRole('tab', { name: '挿入', exact: true }).click()
  await button(form(page), '表を挿入').click()
  const table = body.getByRole('table')
  await expect(table).toBeVisible()
  return table
}

async function save(page: Page, documentKey: string) {
  const saveButton = button(form(page), '保存')
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === editPath(documentKey) && r.request().method() === 'POST'),
    saveButton.click(),
  ])
  expect(response.status()).toBe(200)
  await expect(saveButton).toBeDisabled()
}

async function view(page: Page, title: string) {
  await button(form(page), '閲覧に戻る').click()
  await expect(article(page, title)).toHaveAttribute('aria-busy', 'false')
}

async function storedTable(page: Page, documentKey: string) {
  const { body } = await snapshot(page, documentKey)
  expect(body?.schema_version).toBe(9)
  const tables = body!['doc-root'].children.filter((node): node is TableNode<true> => node.type === 'table')
  expect(tables).toHaveLength(1)
  return tables[0]
}

async function openTableSettings(page: Page, table: Locator) {
  await table.locator('th, td').first().click({ button: 'right' })
  await menu(page, '表の詳細設定').click()
  const settings = dialog(page, '表の詳細設定')
  await expect(settings).toBeVisible()
  return settings
}

const tableId = (settings: Locator) => settings.getByRole('textbox', { name: /^(?:表\s*)?ID/ })
const displayName = (settings: Locator) => settings.getByRole('textbox', { name: /^表示名/ })
const tableDescription = (settings: Locator) => settings.getByRole('textbox', { name: /^説明/ })

async function search(page: Page, query: string, fields: string[], scope: 'WorkShop' | 'Book' = 'WorkShop') {
  await page.getByRole('button', { name: /^詳細検索/ }).click()
  const settings = dialog(page, '詳細検索')
  await settings.getByRole('radio', { name: new RegExp('^現在の' + scope) }).check()
  const fieldGroup = settings.getByRole('group', { name: '検索フィールド' })
  for (const name of ['タイトル', 'ID', '要約', '概要', '見出し', '本文', '表']) {
    await fieldGroup.getByRole('checkbox', { name, exact: true }).setChecked(fields.includes(name))
  }
  await settings.getByRole('checkbox', { name: /^条件式を使う/ }).check()
  await settings.getByLabel('検索語', { exact: true }).fill(query)
  await button(settings, '検索する').click()
  const results = page.getByRole('region', { name: '検索結果', exact: true })
  await expect(results).toHaveAttribute('aria-busy', 'false')
  await expect(results.getByRole('status')).toBeVisible()
  return results.locator('.reader-link')
}

test('表の詳細設定と表題の編集が連動し、保存後も ID・表示名・複数行の説明を閲覧できる', async ({ page, library }) => {
  const title = '表のメタデータ記録'
  const created = await create(page, title)
  const table = await insertTable(page)
  const description = '月の観測時刻を記す\n観測地点を併記する'
  const settings = await openTableSettings(page, table)
  await tableId(settings).fill('moon_1')
  await displayName(settings).fill('月の名前')
  await tableDescription(settings).fill(description)
  await settings.getByLabel('見出し位置').selectOption('first_column')
  await button(settings, '適用').click()
  await expect(settings).toBeHidden()
  await expect(table.locator('caption')).toHaveText('月の名前')
  await expect(table.locator('th[scope=row]')).toHaveCount(2)

  // The visible caption and the metadata display name are one value.
  const caption = table.locator('caption')
  await caption.click()
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+End')
  await page.keyboard.insertText('月の呼び名')
  await expect(caption).toHaveText('月の呼び名')
  await openTableSettings(page, table)
  await expect(displayName(settings)).toHaveValue('月の呼び名')
  await expect(tableId(settings)).toHaveValue('moon_1')
  await expect(tableDescription(settings)).toHaveValue(description)
  await button(settings, 'キャンセル').click()

  await save(page, created.key)
  const stored = await storedTable(page, created.key)
  expect(stored.header).toEqual({
    metadata: { key: expect.stringMatching(/^[A-Za-z0-9_-]{11}$/), id: 'moon_1', display_name: '月の呼び名', description },
    settings: { header_position: 'first_column' },
  })
  await view(page, title)
  await page.reload()
  const reader = article(page, title)
  await expect(reader).toHaveAttribute('aria-busy', 'false')
  const rendered = reader.locator(`[data-anchor="${stored.header.metadata.key}"]`)
  await expect(rendered.getByRole('table', { name: '月の呼び名' })).toBeVisible()
  // Descriptions are presented in the reader's table-detail window.
  await rendered.locator('td').first().click({ button: 'right' })
  await menu(page, '表の詳細').click()
  const details = dialog(page, '表の詳細')
  await expect(details).toBeVisible()
  await expect(details).toContainText('moon_1')
  await expect(details).toContainText('月の呼び名')
  for (const line of description.split('\n')) await expect(details).toContainText(line)
  await button(details, '閉じる').click()
  await expect(details).toBeHidden()

  await edit(page, '基本')
  await expect(table.locator('caption')).toHaveText('月の呼び名')
  await openTableSettings(page, table)
  await expect(tableId(settings)).toHaveValue('moon_1')
  await expect(displayName(settings)).toHaveValue('月の呼び名')
  await expect(tableDescription(settings)).toHaveValue(description)
  await expect(settings.getByLabel('見出し位置')).toHaveValue('first_column')
  await button(settings, 'キャンセル').click()
  await expect(button(form(page), '保存')).toBeDisabled()
  expect(await storedTable(page, created.key)).toEqual(stored)
})

async function uploadImage(page: Page): Promise<AccountImage> {
  const png = await page.evaluate(() => {
    const canvas = document.createElement('canvas')
    canvas.width = 32
    canvas.height = 24
    const ctx = canvas.getContext('2d')!
    ctx.fillStyle = '#3366cc'
    ctx.fillRect(0, 0, 32, 24)
    return canvas.toDataURL('image/png').split(',')[1]
  })
  await chooseAccountAction(page, '画像管理')
  const manager = dialog(page, '画像管理')
  await button(manager, '画像をアップロード').click()
  const uploader = manager.getByRole('region', { name: '画像アップロード', exact: true })
  await uploader.getByLabel('画像ファイルを選択', { exact: true }).setInputFiles({
    name: 'cell-sample.png', mimeType: 'image/png', buffer: Buffer.from(png, 'base64'),
  })
  const pending = uploader.getByRole('form', { name: 'cell-sample.png', exact: true })
  await pending.getByLabel('画像 ID', { exact: true }).fill('cell-sample')
  await pending.getByLabel(/^画像名/).fill('セルの標本')
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/images' && r.request().method() === 'POST'),
    button(pending, 'アップロード').click(),
  ])
  expect(response.ok()).toBe(true)
  const image: AccountImage = await response.json()
  await expect(uploader.getByRole('status')).toHaveText('アップロードしました。')
  await button(manager, '閉じる').click()
  return image
}

// The caller has already placed the caret inside the desired paragraph or empty cell.
async function insertCellImage(page: Page, image: AccountImage, alt: string, description: string) {
  const editor = form(page)
  await editor.getByRole('tab', { name: '挿入', exact: true }).click()
  await button(editor.getByRole('toolbar', { name: '本文の書式', exact: true }), '画像').click()
  const picker = dialog(page, '画像の選択')
  await picker.getByRole('list', { name: '登録済み画像', exact: true })
    .getByRole('button', { name: image.display_name }).click()
  await button(picker, '選択').click()
  const settings = dialog(page, '画像の設定')
  const altField = settings.getByRole('textbox', { name: /^Alt/ })
  await expect(altField).toHaveValue(image.display_name)
  await altField.fill(alt)
  await settings.getByLabel(/^画像要素の説明/).fill(description)
  await button(settings, '挿入').click()
  await expect(settings).toBeHidden()
}

async function caretAfter(paragraph: Locator, prefix: string) {
  await paragraph.click()
  await paragraph.page().keyboard.press('Home')
  for (const _ of prefix) await paragraph.page().keyboard.press('ArrowRight')
}

test('セル内でキーボードとメニューで段落を分割し、画像を段落間・空セルに挿入して保存復元する', async ({ page, library }) => {
  const image = await uploadImage(page)
  const title = 'セル内の段落と画像'
  const created = await create(page, title)
  const table = await insertTable(page)
  const cells = table.locator('td')
  const first = cells.first()
  const second = cells.nth(1)
  const paragraphs = first.locator(':scope > p')
  await paragraphs.first().click()
  await page.keyboard.insertText('春夏秋冬')
  await caretAfter(paragraphs.first(), '春夏')
  await page.keyboard.press('Control+Enter')
  await expect(paragraphs).toHaveText(['春夏', '秋冬'])
  await caretAfter(paragraphs.last(), '秋')
  await page.keyboard.press('Shift+F10')
  await menu(page, 'セル内で段落を分割').click()
  await expect(paragraphs).toHaveText(['春夏', '秋', '冬'])

  await caretAfter(paragraphs.first(), '春')
  await insertCellImage(page, image, '薄明の標本', '標本の測定記録')
  await expect(paragraphs).toHaveText(['春', '夏', '秋', '冬'])
  await expect(first.locator(':scope > figure')).toHaveCount(1)
  await expect(first.locator(':scope > p + figure + p')).toHaveText('夏')
  await expect(first.getByRole('img', { name: '薄明の標本', exact: true })).toBeVisible()
  await second.locator('p').click()
  await insertCellImage(page, image, '夜間の標本', '空セルに挿入した画像')
  await expect(second.locator(':scope > p')).toHaveCount(0)
  await expect(second.locator(':scope > figure')).toHaveCount(1)
  await expect(bodyEditor(page).locator('figure')).toHaveCount(2)

  await save(page, created.key)
  const stored = await storedTable(page, created.key)
  const [left, right] = stored.body.rows[1].cols
  const paragraph = (text: string) => expect.objectContaining({ type: 'paragraph', key: expect.any(String),
    children: [expect.objectContaining({ type: 'text', text })] })
  expect(left).toMatchObject({ type: 'table_cell', children: [
    paragraph('春'), expect.objectContaining({ type: 'image', key: expect.any(String), image_key: image.key,
      alt: '薄明の標本', element_description: '標本の測定記録' }), paragraph('夏'), paragraph('秋'), paragraph('冬'),
  ] })
  expect(right).toMatchObject({ type: 'table_cell', children: [expect.objectContaining({
    type: 'image', key: expect.any(String), image_key: image.key, alt: '夜間の標本', element_description: '空セルに挿入した画像',
  })] })

  await view(page, title)
  await page.reload()
  const reader = article(page, title)
  await expect(reader).toHaveAttribute('aria-busy', 'false')
  const readerCells = reader.getByRole('cell')
  await expect(readerCells.first().locator(':scope > p')).toHaveText(['春', '夏', '秋', '冬'])
  await expect(readerCells.first().locator(':scope > p + figure + p')).toHaveText('夏')
  await expect(readerCells.nth(1).locator(':scope > p')).toHaveCount(0)
  for (const alt of ['薄明の標本', '夜間の標本']) {
    const loaded = reader.getByRole('img', { name: alt, exact: true })
    await expect(loaded).toHaveJSProperty('naturalWidth', 32)
  }
  await edit(page, '基本')
  await expect(paragraphs).toHaveText(['春', '夏', '秋', '冬'])
  await expect(first.locator(':scope > p + figure + p')).toHaveText('夏')
  await expect(second.locator(':scope > p')).toHaveCount(0)
  await expect(second.getByRole('img', { name: '夜間の標本', exact: true })).toBeVisible()
  await expect(button(form(page), '保存')).toBeDisabled()
  expect(await storedTable(page, created.key)).toEqual(stored)
  await view(page, title)

  for (const query of ['薄明の標本', '標本の測定記録']) {
    const hits = await search(page, query, ['本文'])
    await expect(hits).toHaveCount(1)
    await expect(hits.first()).toContainText(title)
    await hits.first().click()
    await expect(reader.getByRole('img', { name: '薄明の標本', exact: true })).toBeVisible()
  }
})

function tableFixture(metadata: TableMetadata, text: string): TableNode<true> {
  return {
    type: 'table', header: { metadata, settings: {} }, body: { rows: [{ type: 'table_row', key: key(), cols: [{
      type: 'table_cell', key: key(), children: [{ type: 'paragraph', key: key(), children: [{ type: 'text', key: key(), text }] }],
    }] }] },
  }
}

test('詳細検索の表フィールドは表ごとに条件式を評価し、同一文書の複数結果から閉じた表へ移動する', async ({ page, library }) => {
  const title = '天体観測の資料'
  const created = await create(page, title)
  await view(page, title)
  const original = await snapshot(page, created.key)
  const first = { key: key(), id: 'lunar_9', display_name: '周回表 月面', description: '光度観測' }
  const second = { key: key(), id: 'solar_9', display_name: '周回表 太陽', description: '磁場観測' }
  const body: EditableBody = {
    schema_version: 9, 'doc-root': { ...original.body!['doc-root'], children: [
      { type: 'collapse', key: key(), title: '月の記録', default_close: true, children: [tableFixture(first, '北半球')] },
      { type: 'collapse', key: key(), title: '太陽の記録', default_close: true, children: [tableFixture(second, '南半球')] },
    ] },
  }
  // Seed only the document's v9 body, so this test isolates search/navigation from the editor UI.
  expect(await postDocument(page, editPath(created.key), 'update', {
    base_revision: original.revision, request_id: randomUUID(), body,
  })).toBe(200)
  await library.reindex(owner)
  await page.reload()
  await entry(tree(page), book.title).dblclick()
  await expect(article(page, book.title)).toHaveAttribute('aria-busy', 'false')

  const reader = article(page, title)
  const anchored = (metadata: TableMetadata) => reader.locator(`[data-anchor="${metadata.key}"]`)
  for (const scope of ['WorkShop', 'Book'] as const) {
    // ID, caption and description are individually searchable, even when the AND terms span fragments.
    let hits = await search(page, 'lunar_9 AND 月面 AND 光度観測', ['表'], scope)
    await expect(hits).toHaveCount(1)
    await expect(hits.first()).toContainText(first.key)
    hits = await search(page, 'lunar_9 AND 磁場観測', ['表'], scope)
    await expect(hits).toHaveCount(0)
    hits = await search(page, '北半球', ['表'], scope)
    await expect(hits).toHaveCount(0)

    hits = await search(page, '周回表', ['表'], scope)
    await expect(hits).toHaveCount(2)
    for (const metadata of [first, second]) {
      const result = hits.filter({ hasText: metadata.key })
      await expect(result).toHaveCount(1)
      await expect(result).toContainText(title)
      await result.click()
      await expect(reader).toHaveAttribute('aria-busy', 'false')
      await expect(anchored(metadata)).toBeInViewport()
      await expect(anchored(metadata).getByRole('table', { name: metadata.display_name })).toBeVisible()
      const collapse = reader.locator('.reader-collapse').filter({ has: page.locator(`[data-anchor="${metadata.key}"]`) })
      await expect(collapse).toHaveJSProperty('open', true)
      await collapse.locator(':scope > summary').click()
      await expect(anchored(metadata)).toBeHidden()
      await button(page, '検索結果へ戻る').click()
      await expect(hits).toHaveCount(2)
    }

    // Mixed fields retain document-level evaluation and deduplication.
    hits = await search(page, 'lunar_9 AND 磁場観測', ['表', '本文'], scope)
    await expect(hits).toHaveCount(1)
    await expect(hits.first()).toContainText(title)
  }
})
