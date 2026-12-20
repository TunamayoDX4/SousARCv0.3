import { expect, type Locator, type Page } from '@playwright/test'
import { imageUrl, type AccountImage } from '../../src/images/types.ts'
import type { BlockNode, InlineNode } from '../../src/reader/types.ts'
import { button, chooseAccountAction } from './auth-helpers.ts'
import {
  article, confirmPage, edit, editPath, form, openChildPageDialog, pageTitle, snapshot, test,
} from './editor-library.ts'

test.use({
  browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off',
  viewport: { width: 1280, height: 840 },
})

const title = '本文のインライン画像'
const alt = '小さな観測画像'
const description = '行内には出さない観測画像の説明'
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true })
const bodyEditor = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const placement = (settings: Locator, name: 'インライン画像' | 'ブロック画像') =>
  settings.getByRole('radio', { name, exact: true })

async function upload(page: Page, id: string, displayName: string, width: number, height: number): Promise<AccountImage> {
  const png = await page.evaluate(({ width, height }) => {
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    const ctx = canvas.getContext('2d')!
    ctx.fillStyle = '#3567af'
    ctx.fillRect(0, 0, width, height)
    ctx.fillStyle = '#f5cf41'
    ctx.fillRect(0, 0, width / 3, height / 2)
    return canvas.toDataURL('image/png').split(',')[1]
  }, { width, height })
  await chooseAccountAction(page, '画像管理')
  const manager = dialog(page, '画像管理')
  await button(manager, '画像をアップロード').click()
  const uploader = manager.getByRole('region', { name: '画像アップロード', exact: true })
  const filename = id + '.png'
  await uploader.getByLabel('画像ファイルを選択', { exact: true }).setInputFiles({
    name: filename, mimeType: 'image/png', buffer: Buffer.from(png, 'base64'),
  })
  const pending = uploader.getByRole('form', { name: filename, exact: true })
  await pending.getByLabel('画像 ID', { exact: true }).fill(id)
  await pending.getByLabel(/^画像名/).fill(displayName)
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/images' && r.request().method() === 'POST'),
    button(pending, 'アップロード').click(),
  ])
  expect(response.status()).toBe(201)
  const image: AccountImage = await response.json()
  expect(image).toMatchObject({ id, display_name: displayName, width, height })
  await expect(uploader.getByRole('status')).toHaveText('アップロードしました。')
  await button(manager, '閉じる').click()
  return image
}

async function chooseImage(page: Page, image: AccountImage) {
  const picker = dialog(page, '画像の選択')
  await picker.getByRole('list', { name: '登録済み画像', exact: true })
    .getByRole('button', { name: image.display_name }).click()
  await button(picker, '選択').click()
}

async function insertSettings(page: Page, image: AccountImage) {
  await form(page).getByRole('tab', { name: '挿入', exact: true }).click()
  await button(form(page).getByRole('toolbar', { name: '本文の書式', exact: true }), '画像').click()
  await chooseImage(page, image)
  const settings = dialog(page, '画像の設定')
  await expect(placement(settings, 'インライン画像')).toBeChecked()
  await expect(placement(settings, 'ブロック画像')).toBeEnabled()
  return settings
}

async function imageAction(image: Locator, action: string) {
  await image.getByRole('img').click({ button: 'right' })
  await image.page().getByRole('menuitem', { name: action, exact: true }).click()
}

async function save(page: Page, key: string) {
  const saveButton = button(form(page), '保存')
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === editPath(key) && r.request().method() === 'POST'),
    saveButton.click(),
  ])
  expect(response.status()).toBe(200)
  await expect(saveButton).toBeDisabled()
  const { body } = await snapshot(page, key)
  expect(body?.schema_version).toBe(10)
  return body!['doc-root'].children
}

async function view(page: Page, title: string) {
  await button(form(page), '閲覧に戻る').click()
  await page.reload()
  const reader = article(page, title)
  await expect(reader).toHaveAttribute('aria-busy', 'false')
  return reader
}

type Paragraph = Extract<BlockNode<true>, { type: 'paragraph' }>
type InlineImage = Extract<InlineNode<true>, { type: 'inline_image' }>

function paragraph(node: BlockNode<true>): Paragraph {
  expect(node.type).toBe('paragraph')
  if (node.type !== 'paragraph') throw new Error('段落が必要です')
  return node
}

function inlineImage(node: InlineNode<true>): InlineImage {
  expect(node.type).toBe('inline_image')
  if (node.type !== 'inline_image') throw new Error('インライン画像が必要です')
  return node
}

// An empty baseline-aligned inline box locates the actual text baseline.
// Insert and remove the probe in the same evaluation, leaving the DOM intact.
async function expectInlineLayout(wrapper: Locator, width: number, height: number) {
  const image = wrapper.getByRole('img')
  await expect(image).toHaveJSProperty('complete', true)
  await expect(image).toHaveCSS('width', width + 'px')
  await expect(image).toHaveCSS('height', height + 'px')
  const layout = await wrapper.evaluate(el => {
    const probe = document.createElement('span')
    probe.style.cssText = 'display:inline-block;width:0;height:0;padding:0;margin:0;border:0;vertical-align:baseline'
    el.before(probe)
    try {
      const image = el.querySelector('img')!.getBoundingClientRect()
      const parent = el.parentElement!.getBoundingClientRect()
      return {
        baselineDelta: Math.abs(image.bottom - probe.getBoundingClientRect().bottom),
        lineHeight: parent.height,
        imageHeight: image.height,
      }
    } finally {
      probe.remove()
    }
  })
  expect(layout.baselineDelta).toBeLessThanOrEqual(1)
  expect(layout.lineHeight).toBeGreaterThanOrEqual(layout.imageHeight)
}

test('本文の既定インライン挿入、右クリックと設定による配置切替、Undo、再読込とビューワ', async ({ page, library: _library }) => {
  const image = await upload(page, 'inline-small', '行内標本', 48, 36)
  const creation = await openChildPageDialog(page)
  await pageTitle(creation).fill(title)
  const { entry } = await confirmPage(page, title)
  const body = bodyEditor(page)
  const paragraphs = body.locator('p')
  const inline = body.locator('span.editor-inline-image')
  const block = body.locator('figure.editor-image')
  const undo = button(form(page), '取り消し')
  const redo = button(form(page), 'やり直し')
  await paragraphs.first().click()
  await page.keyboard.insertText('前半後半')
  const initial = await save(page, entry.key)
  const originalKey = paragraph(initial[0]).key

  await paragraphs.first().click()
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+ArrowRight')
  await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe('前半')
  const settings = await insertSettings(page, image)
  await settings.getByRole('textbox', { name: 'Alt', exact: true }).fill(alt)
  await settings.getByRole('textbox', { name: '画像要素の説明', exact: true }).fill(description)
  await expect(settings.getByRole('checkbox', { name: 'ビューワを利用' })).toBeChecked()
  await expect(settings.getByRole('checkbox', { name: 'サムネイルを利用' })).not.toBeChecked()
  await button(settings, '挿入').click()
  await expect(inline).toBeVisible()
  await expect(block).toHaveCount(0)
  await expect(paragraphs).toHaveCount(1)
  await expect(body.getByText(description, { exact: true })).toBeHidden()
  await expect(inline.getByRole('img')).toHaveJSProperty('naturalWidth', 48)
  await expectInlineLayout(inline, 48, 36)
  const inserted = paragraph((await save(page, entry.key))[0])
  expect(inserted.key).toBe(originalKey)
  expect(inserted.children).toEqual([
    expect.objectContaining({ type: 'text', text: '前半' }),
    expect.objectContaining({ type: 'inline_image', key: expect.stringMatching(/^[A-Za-z0-9_-]{11}$/),
      image_key: image.key, alt, element_description: description, viewer_enabled: true }),
    expect.objectContaining({ type: 'text', text: '後半' }),
  ])
  const element = inlineImage(inserted.children[1])
  const originalReader = await view(page, title)
  await expectInlineLayout(originalReader.locator('span.reader-inline-image'), 48, 36)
  await expect(originalReader.getByText(description, { exact: true })).toBeHidden()
  await edit(page, '基本')
  await expect(inline).toBeVisible()
  await expect(button(form(page), '保存')).toBeDisabled()

  await imageAction(inline, 'ブロック画像にする')
  await expect(block).toBeVisible()
  await expect(inline).toHaveCount(0)
  await expect(paragraphs).toHaveText(['前半', '後半'])
  await expect(block.getByText(description, { exact: true })).toBeVisible()
  await undo.click()
  await expect(inline).toBeVisible()
  await expect(block).toHaveCount(0)
  await expect(paragraphs).toHaveCount(1)
  await expect(button(form(page), '保存')).toBeDisabled()
  await redo.click()
  await expect(block).toBeVisible()

  const split = await save(page, entry.key)
  expect(split).toHaveLength(3)
  expect(split[0]).toMatchObject({ type: 'paragraph', key: originalKey,
    children: [expect.objectContaining({ type: 'text', text: '前半' })] })
  expect(split[1]).toEqual({ ...element, type: 'image' })
  expect(split[2]).toMatchObject({ type: 'paragraph', key: expect.any(String),
    children: [expect.objectContaining({ type: 'text', text: '後半' })] })
  expect(paragraph(split[2]).key).not.toBe(originalKey)

  // The preceding paragraph receives the image; the following paragraph stays separate.
  await imageAction(block, 'インライン画像にする')
  await expect(paragraphs).toHaveCount(2)
  await expect(paragraphs.first().locator('span.editor-inline-image')).toBeVisible()
  await expect(paragraphs.last()).toHaveText('後半')
  await undo.click()
  await expect(block).toBeVisible()
  await expect(paragraphs).toHaveText(['前半', '後半'])

  // Change placement and thumbnail in the same settings operation.
  await imageAction(block, '画像の設定')
  await expect(placement(settings, 'ブロック画像')).toBeChecked()
  await expect(settings.getByRole('textbox', { name: '画像要素の説明', exact: true })).toHaveValue(description)
  await placement(settings, 'インライン画像').check()
  await settings.getByRole('checkbox', { name: 'サムネイルを利用' }).check()
  await settings.getByLabel('幅', { exact: true }).fill('24px')
  await button(settings, '適用').click()
  await expect(inline).toBeVisible()
  await expectInlineLayout(inline, 24, 18)
  await undo.click()
  await expect(block).toBeVisible()
  await expect(block.getByRole('img')).toHaveCSS('width', '48px')
  await expect(button(form(page), '保存')).toBeDisabled()
  await redo.click()
  await expect(inline).toBeVisible()
  await expectInlineLayout(inline, 24, 18)

  const converted = await save(page, entry.key)
  expect(converted).toHaveLength(2)
  expect(converted[0]).toMatchObject({ type: 'paragraph', key: originalKey, children: [
    expect.objectContaining({ type: 'text', text: '前半' }),
    { ...element, thumbnail: { width: '24px' } },
  ] })
  expect(converted[1]).toEqual(split[2])

  const reader = await view(page, title)
  const rendered = reader.locator('span.reader-inline-image')
  await expect(rendered.getByRole('img')).toHaveAttribute('src', imageUrl(image.key))
  await expect(rendered.getByRole('img')).toHaveJSProperty('naturalWidth', 48)
  await expectInlineLayout(rendered, 24, 18)
  await expect(reader.locator('figure.reader-image')).toHaveCount(0)
  await expect(reader.getByText(description, { exact: true })).toBeHidden()
  await rendered.getByRole('img').click()
  const viewer = dialog(page, '画像ビューワ')
  await expect(viewer).toBeVisible()
  await expect(viewer.getByText(description, { exact: true })).toBeVisible()
  await expect(viewer.getByRole('img', { name: alt, exact: true })).toHaveJSProperty('naturalWidth', 48)
  await button(viewer, '原寸').click()
  await expect(viewer.getByRole('status', { name: '倍率', exact: true })).toHaveText('100%')
  await button(viewer, '閉じる').click()
  await expect(viewer).toBeHidden()

  await edit(page, '基本')
  await expectInlineLayout(inline, 24, 18)
  await expect(paragraphs).toHaveCount(2)
  await expect(button(form(page), '保存')).toBeDisabled()
  expect((await snapshot(page, entry.key)).body!['doc-root'].children).toEqual(converted)
  await inline.getByRole('img').click()
  await expect(inline).toHaveClass(/ProseMirror-selectednode/)
  await page.keyboard.press('Delete')
  await expect(inline).toHaveCount(0)
  await expect(paragraphs).toHaveText(['前半', '後半'])
  await undo.click()
  await expect(inline).toBeVisible()
  await expect(button(form(page), '保存')).toBeDisabled()

  await view(page, title)
  await chooseAccountAction(page, '画像管理')
  const manager = dialog(page, '画像管理')
  const details = manager.getByRole('region', { name: '画像情報', exact: true })
  await expect(details.getByRole('heading', { name: image.display_name, exact: true })).toBeVisible()
  await button(manager, '削除').click()
  await expect(details.getByText(`「${image.display_name}」を削除しますか？`, { exact: false })).toBeVisible()
  const [deleted] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === imageUrl(image.key) + '/delete' && r.request().method() === 'POST'),
    button(details, '削除する').click(),
  ])
  expect(deleted.status()).toBe(204)
  await button(manager, '閉じる').click()
  for (const reload of [false, true]) {
    if (reload) {
      await page.reload()
      await expect(reader).toHaveAttribute('aria-busy', 'false')
    }
    await expect(rendered.getByText(alt, { exact: true })).toBeVisible()
    await expect(rendered.getByRole('img')).toHaveCount(0)
    await expect(reader.getByText(description, { exact: true })).toBeHidden()
  }
  expect((await snapshot(page, entry.key)).body!['doc-root'].children).toEqual(converted)
  await edit(page, '基本')
  await expect(inline.getByText(alt, { exact: true })).toBeVisible()
  await expect(inline.getByRole('img')).toBeHidden()
  await expect(body.getByText(description, { exact: true })).toBeHidden()
  await expect(button(form(page), '保存')).toBeDisabled()
})

test('ブロック挿入で本文を分割し、インラインへの切替と画像差し替え後も参照と比率を保つ', async ({ page, library: _library }) => {
  const small = await upload(page, 'replace-small', '差し替え前の標本', 48, 36)
  const large = await upload(page, 'replace-large', '差し替え後の標本', 1600, 800)
  const title = '画像差し替えの記録'
  const creation = await openChildPageDialog(page)
  await pageTitle(creation).fill(title)
  const { entry } = await confirmPage(page, title)
  const body = bodyEditor(page)
  const paragraphs = body.locator('p')
  const inline = body.locator('span.editor-inline-image')
  const block = body.locator('figure.editor-image')
  await paragraphs.first().click()
  await page.keyboard.insertText('先頭末尾')
  const initial = await save(page, entry.key)
  await paragraphs.first().click()
  await page.keyboard.press('Home')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  const settings = await insertSettings(page, small)
  await placement(settings, 'ブロック画像').check()
  await settings.getByRole('textbox', { name: 'Alt', exact: true }).fill(alt)
  await settings.getByRole('textbox', { name: '画像要素の説明', exact: true }).fill(description)
  await button(settings, '挿入').click()
  await expect(block).toBeVisible()
  await expect(paragraphs).toHaveText(['先頭', '末尾'])
  const inserted = await save(page, entry.key)
  expect(inserted).toHaveLength(3)
  expect(paragraph(inserted[0]).key).toBe(paragraph(initial[0]).key)
  const original = inserted[1]
  expect(original).toMatchObject({ type: 'image', image_key: small.key, alt, element_description: description })
  await imageAction(block, 'インライン画像にする')
  await expect(inline).toBeVisible()
  await imageAction(inline, '画像を差し替え')
  await chooseImage(page, large)
  await expect(inline.getByRole('img')).toHaveAttribute('src', imageUrl(large.key))
  await expect(block).toHaveCount(0)
  await expect(paragraphs).toHaveCount(2)
  const assertScaled = async (wrapper: Locator) => {
    const img = wrapper.getByRole('img')
    await expect(img).toHaveJSProperty('naturalWidth', large.width)
    await expect(img).toHaveJSProperty('naturalHeight', large.height)
    const bounds = (await img.boundingBox())!
    expect(bounds.width).toBeGreaterThan(0)
    expect(bounds.width).toBeLessThan(large.width)
    expect(Math.abs(bounds.width / bounds.height - 2)).toBeLessThan(0.01)
    const parent = await wrapper.locator('..').boundingBox()
    expect(bounds.width).toBeLessThanOrEqual(parent!.width + 1)
  }
  await assertScaled(inline)
  const stored = await save(page, entry.key)
  expect(stored).toHaveLength(2)
  expect(paragraph(stored[0]).children[1]).toEqual({ ...original, type: 'inline_image', image_key: large.key })
  expect(stored[1]).toEqual(inserted[2])
  const reader = await view(page, title)
  const rendered = reader.locator('span.reader-inline-image')
  await assertScaled(rendered)
  await expect(reader.getByText(description, { exact: true })).toBeHidden()
})
