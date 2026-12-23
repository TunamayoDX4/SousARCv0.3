import { expect, type Locator, type Page } from '@playwright/test'
import { account, button, chooseAccountAction } from './auth-helpers.ts'
import {
  article, book, confirmPage, edit, editPath, entry, form, openChildPageDialog, owner, pageTitle,
  snapshot, test, tree,
} from './editor-library.ts'

// The account registration uses a virtual authenticator. Keep its recovery codes out of artifacts.
const viewport = { width: 1280, height: 840 }
test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport })

const bodyEditor = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const windowNamed = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true })
const baseText = '月影'
const reading = 'つきかげ'
const foreground = '#3366cc'
const background = '#fff0aa'
const collapseTitle = '夜の記録'
const headingTitle = '月光の観察'
const boxTitle = '観察の要点'

async function createPage(page: Page, title: string) {
  const dialog = await openChildPageDialog(page)
  await pageTitle(dialog).fill(title)
  return confirmPage(page, title)
}

async function save(page: Page, key: string) {
  const saveButton = button(form(page), '保存')
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === editPath(key) && r.request().method() === 'POST'),
    saveButton.click(),
  ])
  expect(response.status()).toBe(200)
  await expect(saveButton).toBeDisabled()
}

async function view(page: Page, title: string) {
  await button(form(page), '閲覧に戻る').click()
  await expect(article(page, title)).toHaveAttribute('aria-busy', 'false')
}

async function selectBase(paragraph: Locator, caret = false) {
  await paragraph.click()
  // Select the rendered base text without placing the browser selection inside its annotation.
  await paragraph.evaluate((element, { base, caret }) => {
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (node.textContent !== base || node.parentElement?.closest('rt')) continue
      const range = document.createRange()
      range.setStart(node, caret ? 1 : 0)
      range.setEnd(node, caret ? 1 : base.length)
      const selection = getSelection()!
      selection.removeAllRanges()
      selection.addRange(range)
      return
    }
    throw new Error('ルビの親文字が見つかりません')
  }, { base: baseText, caret })
}

async function openFormat(page: Page, tab: '基本' | '挿入', name: string, title = name) {
  const ribbon = form(page)
  const tabButton = ribbon.getByRole('tab', { name: tab, exact: true })
  if (await tabButton.getAttribute('aria-selected') !== 'true') await tabButton.click()
  await button(ribbon.getByRole('toolbar', { name: '本文の書式', exact: true }), name).click()
  const dialog = windowNamed(page, title)
  await expect(dialog).toBeVisible()
  return dialog
}

async function apply(dialog: Locator) {
  await button(dialog, '適用').click()
  await expect(dialog).toBeHidden()
}

async function insertCollapse(page: Page) {
  const dialog = await openFormat(page, '挿入', '折りたたみ')
  await dialog.getByLabel('タイトル', { exact: true }).fill(collapseTitle)
  await expect(dialog.getByRole('checkbox', { name: '初期状態を閉じる', exact: true })).toBeChecked()
  await apply(dialog)
  return bodyEditor(page).locator('.reader-collapse')
}

async function insertImportantBox(page: Page) {
  const dialog = await openFormat(page, '挿入', '囲み枠')
  await dialog.getByRole('combobox', { name: '種類', exact: true }).selectOption({ label: '重要' })
  await dialog.getByLabel('タイトル', { exact: true }).fill(boxTitle)
  await apply(dialog)
}

async function setColor(page: Page, paragraph: Locator, name: '文字色' | '背景色', color: string) {
  await selectBase(paragraph)
  const dialog = await openFormat(page, '基本', name)
  await dialog.getByLabel('HEX', { exact: true }).fill(color)
  await apply(dialog)
}

async function openFrameSettings(page: Page, target: Locator, frame: '折りたたみ' | '囲み枠') {
  await target.click({ button: 'right' })
  const name = frame + 'の設定'
  await page.getByRole('menuitem', { name, exact: true }).click()
  const dialog = page.getByRole('dialog', { name: new RegExp(`^${frame}(の設定)?$`) })
  await expect(dialog).toBeVisible()
  return dialog
}

test('v7 の5要素を組み合わせた Page を保存し、読み検索と折りたたみ内の見出しリンクを使う', async ({ page, library }) => {
  expect(new URL(library.url).protocol).toBe('https:')
  const title = '天体観察の記録'
  const { entry: created } = await createPage(page, title)
  const body = bodyEditor(page)
  const reader = article(page, title)
  const collapseInReader = reader.locator('.reader-collapse')
  const destination = collapseInReader.locator('h2').filter({ hasText: headingTitle })
  const rubyInReader = collapseInReader.locator('.reader-box[data-kind="important"] ruby')

  await test.step('折りたたみの中に見出しと重要枠を作り、親文字にルビと両方の色を適用する', async () => {
    const paragraph = body.locator('p')
    await paragraph.click()
    await page.keyboard.insertText(headingTitle)
    await page.keyboard.press('Home')
    await page.keyboard.press('Shift+End')
    const collapse = await insertCollapse(page)
    const titleParagraph = collapse.locator('.reader-frame-body p')
    await expect(titleParagraph).toHaveText(headingTitle)
    await form(page).getByRole('tab', { name: '基本', exact: true }).click()
    await titleParagraph.click()
    await form(page).getByRole('combobox', { name: '見出し', exact: true }).selectOption('2')
    const heading = collapse.getByRole('heading', { level: 2, name: headingTitle, exact: true })
    await heading.click()
    await page.keyboard.press('End')
    await page.keyboard.press('Enter')
    await page.keyboard.insertText(baseText)
    await selectBase(collapse.locator('p'))
    await insertImportantBox(page)

    const boxed = collapse.locator('.reader-box[data-kind="important"] p')
    await selectBase(boxed)
    const ruby = await openFormat(page, '基本', 'ルビ')
    await ruby.getByLabel('読み', { exact: true }).fill(reading)
    await apply(ruby)
    await expect(boxed.locator('ruby rt')).toHaveText(reading)
    await setColor(page, boxed, '文字色', foreground)
    await setColor(page, boxed, '背景色', background)
    await expect(boxed.locator('span[data-text-color]')).toHaveCSS('color', 'rgb(51, 102, 204)')
    await expect(boxed.locator('span[data-background-color]')).toHaveCSS('background-color', 'rgb(255, 240, 170)')
    await collapse.screenshot({ path: test.info().outputPath('editing.png') })

    await save(page, created.key)
    const stored = await snapshot(page, created.key)
    expect(stored.body?.schema_version).toBe(10)
    expect(stored.body?.['doc-root'].children).toEqual([expect.objectContaining({
      type: 'collapse', title: collapseTitle, default_close: true,
      children: [expect.objectContaining({ type: 'section', heading: { level: 2, title: headingTitle },
        children: [expect.objectContaining({ type: 'box', title: boxTitle, kind: 'important' })] })],
    })])

    const headingToggle = collapse.getByRole('button', { name: /見出しを折りたたむ/ })
    await headingToggle.click()
    await expect(boxed).toBeHidden()
    await expect(heading).toBeVisible()
    await heading.click()
    await page.keyboard.press('Shift+F10')
    await page.getByRole('menuitem', { name: '見出しを開く', exact: true }).click()
    await expect(boxed).toBeVisible()
    const toggle = collapse.getByText(collapseTitle, { exact: true })
    await toggle.click()
    await expect(boxed).toBeHidden()
    await expect(button(form(page), '保存')).toBeDisabled()
    await toggle.click()
    await expect(boxed).toBeVisible()
    await expect(button(form(page), '保存')).toBeDisabled()
  })

  const anchor = await test.step('再読み込みで初期状態と装飾を復元する', async () => {
    await view(page, title)
    await page.reload()
    await expect(reader).toHaveAttribute('aria-busy', 'false')
    await expect(destination).toBeHidden()
    await collapseInReader.getByText(collapseTitle, { exact: true }).click()
    await expect(destination).toBeVisible()
    await expect(rubyInReader.locator('rt')).toHaveText(reading)
    const colored = collapseInReader.locator('span[data-text-color]')
    const highlighted = collapseInReader.locator('span[data-background-color]')
    await expect(colored).toContainText(baseText)
    await expect(colored).toHaveCSS('color', 'rgb(51, 102, 204)')
    await expect(highlighted).toContainText(baseText)
    await expect(highlighted).toHaveCSS('background-color', 'rgb(255, 240, 170)')
    await collapseInReader.screenshot({ path: test.info().outputPath('reading.png') })
    const key = await destination.locator('..').getAttribute('data-anchor')
    expect(key).toMatch(/^[A-Za-z0-9_-]{11}$/)
    await collapseInReader.getByText(collapseTitle, { exact: true }).click()
    await expect(destination).toBeHidden()
    return key
  })

  await test.step('リンク選択の見出しから保存したリンクで移動し、閉じた祖先を開く', async () => {
    await entry(tree(page), book.title).dblclick()
    await expect(article(page, book.title)).toHaveAttribute('aria-busy', 'false')
    await edit(page, '基本')
    await bodyEditor(page).locator('p').first().click()
    await page.keyboard.press('End')
    await page.keyboard.press('Enter')
    const linkDialog = await openFormat(page, '基本', '内部リンク', 'リンクの編集')
    await linkDialog.getByRole('searchbox', { name: 'リンク先を検索', exact: true }).fill(title)
    await linkDialog.getByRole('button', { name: title }).click()
    await linkDialog.getByRole('searchbox', { name: '文書内を検索', exact: true }).fill(headingTitle)
    await linkDialog.getByRole('treeitem', { name: headingTitle }).click()
    await expect(linkDialog).toBeHidden()

    const href = 'sarcdoc:' + created.key + '#' + anchor
    await expect(bodyEditor(page).locator(`a[href="${href}"]`)).toBeVisible()
    await save(page, book.key)
    await view(page, book.title)
    await article(page, book.title).locator(`a[href="${href}"]`).click()
    await expect(destination).toBeInViewport()
    await expect(rubyInReader).toBeVisible()

    const headingToggle = destination.locator('..').locator(':scope > details > summary')
    await headingToggle.click()
    await expect(destination).toBeVisible()
    await expect(rubyInReader).toBeHidden()
    await headingToggle.click()
    await expect(rubyInReader).toBeVisible()
    await collapseInReader.getByText(collapseTitle, { exact: true }).click()
    await expect(destination).toBeHidden()
  })

  await test.step('親文字と異なる読みで本文を検索し、該当 Page を開く', async () => {
    const search = page.getByRole('search')
    await search.getByRole('searchbox', { name: '検索語', exact: true }).fill(reading)
    await button(search, 'Search').click()
    const results = page.getByRole('region', { name: '検索結果', exact: true })
    await expect(results).toHaveAttribute('aria-busy', 'false')
    const hit = entry(results, title)
    await expect(hit).toContainText(baseText)
    await hit.click()
    await expect(destination).toBeInViewport()
    await expect(rubyInReader.locator('rt')).toHaveText(reading)
  })

  await test.step('再ログインして保存した本文を再編集する', async () => {
    await chooseAccountAction(page, 'ログアウト')
    await account(page).getByLabel('利用者 ID').fill(owner)
    await button(account(page), 'ログイン').click()
    await entry(tree(page), title).dblclick()
    await expect(reader).toHaveAttribute('aria-busy', 'false')
    await edit(page, '基本')
    await expect(body.locator('.reader-box ruby rt')).toHaveText(reading)
    await selectBase(body.locator('.reader-box p'), true)
    const ruby = await openFormat(page, '基本', 'ルビ')
    await ruby.getByLabel('読み', { exact: true }).fill('げつえい')
    await apply(ruby)
    await save(page, created.key)
    await view(page, title)
    await collapseInReader.getByText(collapseTitle, { exact: true }).click()
    await expect(rubyInReader.locator('rt')).toHaveText('げつえい')
  })
})

async function editAndRemoveFormats(page: Page) {
  const title = '書式の操作確認'
  const { entry: created } = await createPage(page, title)
  const paragraph = bodyEditor(page).locator('p')
  await paragraph.click()
  await page.keyboard.insertText(baseText)
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+End')
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe(baseText)
  const cancelled = await openFormat(page, '基本', 'ルビ')
  await cancelled.getByLabel('読み', { exact: true }).fill('入力途中')
  await page.keyboard.press('Escape')
  await expect(cancelled).toBeHidden()
  await expect(paragraph.locator('ruby')).toHaveCount(0)

  await selectBase(paragraph)
  let ruby = await openFormat(page, '基本', 'ルビ')
  await ruby.getByLabel('読み', { exact: true }).fill('げつえい')
  await apply(ruby)
  await expect(paragraph.locator('ruby rt')).toHaveText('げつえい')
  await selectBase(paragraph, true)
  ruby = await openFormat(page, '基本', 'ルビ')
  const editReading = ruby.getByLabel('読み', { exact: true })
  await expect(editReading).toHaveValue('げつえい')
  await editReading.fill(reading)
  await apply(ruby)
  await expect(paragraph.locator('ruby rt')).toHaveText(reading)

  await setColor(page, paragraph, '文字色', foreground)
  await setColor(page, paragraph, '背景色', background)
  for (const [name, attribute, property, color] of [
    ['文字色', 'data-text-color', 'color', 'rgb(51, 102, 204)'],
    ['背景色', 'data-background-color', 'background-color', 'rgb(255, 240, 170)'],
  ] as const) {
    const span = paragraph.locator(`span[${attribute}]`)
    await expect(span).toHaveCSS(property, color)
    await selectBase(paragraph)
    const dialog = await openFormat(page, '基本', name)
    await button(dialog, '色を解除').click()
    await expect(span).toHaveCSS(property, color)
    await apply(dialog)
    await expect(span).toHaveCount(0)
    await expect(paragraph.locator('ruby rt')).toHaveText(reading)
  }

  await selectBase(paragraph, true)
  ruby = await openFormat(page, '基本', 'ルビ')
  await button(ruby, '解除').click()
  await expect(ruby).toBeHidden()
  await expect(paragraph.locator('ruby')).toHaveCount(0)
  await expect(paragraph).toHaveText(baseText)

  await selectBase(paragraph)
  const collapse = await insertCollapse(page)
  await expect(collapse.locator('p')).toHaveText(baseText)
  await selectBase(collapse.locator('p'))
  await insertImportantBox(page)
  const box = collapse.locator('.reader-box')
  await expect(box.locator('p')).toHaveText(baseText)
  const boxSettings = await openFrameSettings(page, box.locator('p'), '囲み枠')
  await expect(boxSettings.getByLabel('タイトル', { exact: true })).toHaveValue(boxTitle)
  await button(boxSettings, '解除').click()
  await expect(box).toHaveCount(0)
  await expect(collapse.locator('p')).toHaveText(baseText)
  const collapseSettings = await openFrameSettings(page, collapse.locator('p'), '折りたたみ')
  await expect(collapseSettings.getByLabel('タイトル', { exact: true })).toHaveValue(collapseTitle)
  await button(collapseSettings, '解除').click()
  await expect(collapse).toHaveCount(0)
  await expect(paragraph).toHaveText(baseText)

  await save(page, created.key)
  await view(page, title)
  await expect(article(page, title).locator('p').filter({ hasText: baseText })).toHaveText(baseText)
}

for (const engine of ['chromium', 'firefox', 'webkit'] as const) {
  test(`${engine} でルビの再編集、色の解除、枠の右クリック設定を操作する`, async ({ page, library, playwright }) => {
    if (engine === 'chromium') {
      await editAndRemoveFormats(page)
      return
    }

    // Passkey registration runs in the Chromium fixture. Use its session for the editor in the other engine.
    const browser = await playwright[engine].launch()
    try {
      const context = await browser.newContext({ ignoreHTTPSErrors: true, viewport })
      await context.addCookies(await page.context().cookies())
      const editorPage = await context.newPage()
      await editorPage.goto(library.url)
      await expect(article(editorPage, book.title)).toHaveAttribute('aria-busy', 'false')
      await editAndRemoveFormats(editorPage)
    } finally {
      await browser.close()
    }
  })
}

test('幅360pxで色見本・HEX・標準色選択を同期し、適用と取消を区別する', async ({ page, library: _library }) => {
  await createPage(page, '配色の確認')
  const paragraph = bodyEditor(page).locator('p')
  await paragraph.click()
  await page.keyboard.insertText(baseText)
  await selectBase(paragraph)
  const dialog = await openFormat(page, '基本', '文字色')
  await page.setViewportSize({ width: 360, height: 640 })
  const hex = dialog.getByLabel('HEX', { exact: true })
  const native = dialog.locator('input[type="color"]')
  await button(dialog, '水色').focus()
  await page.keyboard.press('ArrowDown')
  await expect(button(dialog, '青')).toBeFocused()
  await page.keyboard.press('Space')
  await expect(hex).toHaveValue('#2563eb')
  await hex.fill('#12')
  await expect(button(dialog, '適用')).toBeDisabled()
  await hex.fill('#36C')
  await expect(native).toHaveValue('#3366cc')
  await expect(dialog.getByText('SousARC 文字見本')).toHaveCSS('color', 'rgb(51, 102, 204)')
  await expect(paragraph.locator('[data-text-color]')).toHaveCount(0)
  await expect(dialog).toBeInViewport({ ratio: 1 })
  await dialog.screenshot({ path: test.info().outputPath('picker.png') })
  await native.fill('#663399')
  await expect(hex).toHaveValue('#663399')
  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
  await expect(paragraph.locator('[data-text-color]')).toHaveCount(0)
  await page.setViewportSize(viewport)
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe(baseText)
  await setColor(page, paragraph, '文字色', foreground)
  await expect(paragraph.locator('[data-text-color]')).toHaveCount(1)
  await page.keyboard.press('Control+z')
  await expect(paragraph.locator('[data-text-color]')).toHaveCount(0)
  await expect(paragraph).toHaveText(baseText)
})

test('段落の一部分から全体を囲み、閉じた状態で初期設定を変更して次の入力に色を付ける', async ({ page, library: _library }) => {
  const title = '星の記録'
  const { entry: created } = await createPage(page, title)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await page.keyboard.insertText('星を探す')
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+ArrowRight')
  const collapse = await insertCollapse(page)
  await expect(collapse.locator('p')).toHaveText('星を探す')
  const toggle = collapse.getByRole('button', { name: collapseTitle })
  await toggle.click()
  await expect(collapse.locator('p')).toBeHidden()
  const settings = await openFrameSettings(page, toggle, '折りたたみ')
  await settings.getByRole('checkbox', { name: '初期状態を閉じる' }).uncheck()
  await settings.getByLabel('タイトル', { exact: true }).fill('星空')
  await apply(settings)
  await collapse.getByRole('button', { name: '星空' }).click()
  await collapse.locator('p').click()
  await page.keyboard.press('End')
  const box = await openFormat(page, '挿入', '囲み枠')
  await apply(box)
  const empty = collapse.locator('.reader-box[data-kind="plain"] p')
  await expect(empty).toHaveText('')
  const color = await openFormat(page, '基本', '文字色')
  await button(color, '青').click()
  await apply(color)
  await page.keyboard.insertText('北極星')
  await expect(empty.locator('[data-text-color]')).toHaveText('北極星')
  await save(page, created.key)
  await view(page, title)
  await expect(article(page, title).locator('.reader-collapse[open] .reader-box [data-text-color]')).toHaveText('北極星')
})

test('表の複数セルに色を付け、空セル・リンク・ルビを保存して読み直す', async ({ page, library: _library }) => {
  const title = '表の配色'
  const { entry: created } = await createPage(page, title)
  const body = bodyEditor(page)
  await body.locator('p').click()
  await body.evaluate(element => {
    const clipboard = new DataTransfer()
    clipboard.setData('text/html', '<table><tr><td>月影</td><td></td></tr>' +
      '<tr><td><a href="https://example.org/">星座</a></td><td>彗星</td></tr></table>')
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: clipboard, bubbles: true, cancelable: true }))
  })
  const cells = body.locator('td')
  await expect(cells).toHaveText([baseText, '', '星座', '彗星'])
  await selectBase(cells.first())
  const ruby = await openFormat(page, '基本', 'ルビ')
  await ruby.getByLabel('読み', { exact: true }).fill(reading)
  await apply(ruby)
  await setColor(page, cells.first(), '文字色', '#ff0000')
  await cells.last().click()
  await page.keyboard.press('Shift+ArrowLeft')
  await page.keyboard.press('Shift+ArrowUp')
  await expect(body.locator('.table-cell-selected')).toHaveCount(4)
  await expect(button(form(page), 'ルビ')).toBeDisabled()
  await expect(button(form(page), '文字色')).toHaveAttribute('aria-pressed', 'mixed')
  for (const [name, hex] of [['文字色', foreground], ['背景色', background]]) {
    const dialog = await openFormat(page, '基本', name)
    await dialog.getByLabel('HEX', { exact: true }).fill(hex)
    await apply(dialog)
    await expect(body.locator('.table-cell-selected')).toHaveCount(4)
  }
  await expect(cells.locator('a')).toHaveCSS('color', 'rgb(51, 102, 204)')
  await save(page, created.key)
  await view(page, title)
  const saved = article(page, title).locator('td')
  await expect(saved.locator('ruby rt')).toHaveText(reading)
  await expect(saved.locator('[data-text-color]')).toHaveCount(3)
  await expect(saved.locator('[data-background-color]')).toHaveCount(3)
  await expect(saved.locator('a')).toHaveAttribute('href', 'https://example.org/')
  // SSDF may preserve the link outside the span. Check the actual rendered text.
  await expect(saved.getByText('星座', { exact: true })).toHaveCSS('color', 'rgb(51, 102, 204)')
  await expect(saved.nth(1)).toHaveText('')
})
