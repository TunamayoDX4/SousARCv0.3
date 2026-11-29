import { expect, test } from '@playwright/test'
import { book, settings, mockJson, openEditor } from './helpers.ts'

test('fixed accessible tabs keep independent documents and expose only prototype editing controls', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  const { panel, body } = await openEditor(page)
  const viewerTab = page.getByRole('tab', { name: 'Tab0 ビューア', exact: true })
  const editorTab = page.getByRole('tab', { name: 'Tab1 編集', exact: true })
  await expect(page.locator('main').getByRole('tab')).toHaveCount(2)
  await expect(editorTab).toHaveAttribute('aria-selected', 'true')
  await expect(body).toHaveAttribute('aria-multiline', 'true')
  await expect(panel.getByRole('heading', { level: 1 })).toHaveCount(0)
  await expect(panel.getByRole('textbox', { name: 'タグ', exact: true })).toBeHidden()
  await panel.locator('summary:visible').filter({ hasText: /^文書情報$/ }).click()
  await expect(panel.getByRole('textbox', { name: '文書ID', exact: true })).not.toBeEditable()
  await expect(panel.getByRole('button', { name: '保存', exact: true })).toBeDisabled()
  await expect(page.getByRole('button', { name: '新しいタブ', exact: true })).toBeDisabled()
  const tools = panel.getByRole('toolbar', { name: '書式', exact: true }).locator('button, select, input')
  expect(await tools.count()).toBeGreaterThan(0)
  for (const tool of await tools.all()) await expect(tool).toBeDisabled()

  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('スプライトの文化')
  await editorTab.focus()
  await editorTab.press('Home')
  await expect(viewerTab).toHaveAttribute('aria-selected', 'true')
  await expect(viewerTab).toBeFocused()
  const viewer = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
  await expect(page.getByRole('button', { name: 'スプライト設定を開く', exact: true })).toHaveAttribute('aria-current', 'page')
  await page.getByRole('button', { name: 'スプライトの生態を開く', exact: true }).click()
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの生態')
  await viewerTab.focus()
  await viewerTab.press('End')
  await expect(editorTab).toHaveAttribute('aria-selected', 'true')
  await expect(editorTab).toBeFocused()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('スプライトの文化')
  await expect(page.getByRole('button', { name: 'スプライトの文化を開く', exact: true })).toHaveAttribute('aria-current', 'page')
  await editorTab.press('ArrowLeft')
  await expect(viewerTab).toHaveAttribute('aria-selected', 'true')
  await viewerTab.press('ArrowRight')
  await expect(editorTab).toHaveAttribute('aria-selected', 'true')
  expect(errors).toEqual([])
})

test('draft fields and body survive tab and document round trips without changing the viewer or writing data', async ({ page }) => {
  const writes: string[] = []
  page.on('request', (request) => {
    if (!['GET', 'HEAD', 'OPTIONS'].includes(request.method())) writes.push(`${request.method()} ${request.url()}`)
  })
  const { panel, body } = await openEditor(page)
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('仮のスプライト設定')
  await panel.locator('summary:visible').filter({ hasText: /^文書情報$/ }).click()
  await panel.getByRole('textbox', { name: 'タグ', exact: true }).fill('仮タグ')
  await panel.getByRole('textbox', { name: '概要', exact: true }).fill('この内容は画面内だけの仮編集です。')
  await body.fill('スプライト設定の仮本文です。')
  await page.getByRole('tab', { name: 'Tab0 ビューア', exact: true }).click()
  const viewer = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
  await expect(viewer).not.toContainText('スプライト設定の仮本文です。')
  await expect(page.getByRole('button', { name: 'スプライト設定を開く', exact: true })).toBeVisible()
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('仮のスプライト設定')
  await expect(panel.getByRole('textbox', { name: 'タグ', exact: true })).toHaveValue('仮タグ')
  await expect(panel.getByRole('textbox', { name: '概要', exact: true })).toHaveValue('この内容は画面内だけの仮編集です。')
  await expect(body).toHaveText('スプライト設定の仮本文です。')

  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('スプライトの文化')
  await body.fill('文化の仮本文です。')
  await page.getByRole('button', { name: 'スプライト設定を開く', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('仮のスプライト設定')
  await expect(body).toHaveText('スプライト設定の仮本文です。')
  await expect(panel.getByRole('textbox', { name: 'タグ', exact: true })).toHaveValue('仮タグ')
  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await expect(body).toHaveText('文化の仮本文です。')
  expect(writes).toEqual([])
})

test('reset restores original fields and body, and browser reload clears all prototype drafts', async ({ page }) => {
  const { panel, body } = await openEditor(page)
  const originalTitle = await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).inputValue()
  const originalBody = await body.textContent() ?? ''
  await panel.locator('summary:visible').filter({ hasText: /^文書情報$/ }).click()
  const originalTags = await panel.getByRole('textbox', { name: 'タグ', exact: true }).inputValue()
  const originalSummary = await panel.getByRole('textbox', { name: '概要', exact: true }).inputValue()
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('変更したタイトル')
  await panel.getByRole('textbox', { name: 'タグ', exact: true }).fill('変更したタグ')
  await panel.getByRole('textbox', { name: '概要', exact: true }).fill('変更した概要')
  await body.fill('変更した本文')
  await panel.getByRole('button', { name: '元に戻す', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue(originalTitle)
  await expect(panel.getByRole('textbox', { name: 'タグ', exact: true })).toHaveValue(originalTags)
  await expect(panel.getByRole('textbox', { name: '概要', exact: true })).toHaveValue(originalSummary)
  await expect(body).toHaveText(originalBody)

  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('再読み込みで消えるタイトル')
  await body.fill('再読み込みで消える本文')
  await page.reload()
  await expect(page.getByRole('tab', { name: 'Tab0 ビューア', exact: true })).toHaveAttribute('aria-selected', 'true')
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue(originalTitle)
  await expect(body).toHaveText(originalBody)
})

test('pending and failed navigation reloads preserve the active draft and keep it editable', async ({ page }) => {
  let fail = false
  const requested = Promise.withResolvers<void>()
  const release = Promise.withResolvers<void>()
  await page.route('**/workshop-info.json*', async (route) => {
    if (route.request().resourceType() !== 'fetch' || !fail) return route.continue()
    requested.resolve()
    await release.promise
    await route.fulfill({ status: 503 })
  })
  const { panel, body } = await openEditor(page)
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('再読込中にも保持するタイトル')
  await body.fill('再読込中にも保持する本文')
  fail = true
  const reload = page.getByRole('button', { name: '文書を再読み込み', exact: true })
  await reload.click()
  await requested.promise
  await expect(reload).toBeDisabled()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('再読込中にも保持するタイトル')
  await expect(body).toHaveText('再読込中にも保持する本文')
  release.resolve()
  await expect(page.locator('#doc-nav').getByRole('alert')).toContainText('HTTP 503')
  await expect(body).toHaveText('再読込中にも保持する本文')
  await body.fill('取得失敗後も入力できる本文')
  await expect(body).toHaveText('取得失敗後も入力できる本文')
})

test('successful source reload leaves the draft intact and reset adopts the refreshed original', async ({ page }) => {
  let changed = false
  const updated = structuredClone(settings)
  updated['doc-root'].children = [{ type: 'paragraph', children: [{ type: 'text', text: '再読込後の原本本文です。' }] }]
  await mockJson(page, 'documents/sprite-settings.json', () => changed ? updated : settings)
  const { panel, body } = await openEditor(page)
  const originalTitle = await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).inputValue()
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('原本が更新されても残るタイトル')
  await body.fill('原本が更新されても残る仮本文')
  changed = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(page.getByRole('button', { name: '文書を再読み込み', exact: true })).toBeEnabled()
  await expect(body).toHaveText('原本が更新されても残る仮本文')
  await page.getByRole('tab', { name: 'Tab0 ビューア', exact: true }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })).toContainText('再読込後の原本本文です。')
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  await expect(body).toHaveText('原本が更新されても残る仮本文')
  await panel.getByRole('button', { name: '元に戻す', exact: true }).click()
  await expect(body).toHaveText('再読込後の原本本文です。')
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue(originalTitle)
})

test('paste and drop insert only plain text into the prototype body', async ({ page }) => {
  const { body } = await openEditor(page)
  await body.fill('入力欄:')
  await body.focus()
  await body.press('ControlOrMeta+End')
  await body.evaluate((element) => {
    const transfer = new DataTransfer()
    transfer.setData('text/plain', '貼付 <b>文字</b>')
    transfer.setData('text/html', '<b>貼付文字</b><img src="invalid-paste" onerror="window.pasteExecuted = true">')
    element.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: transfer }))
  })
  await expect(body).toContainText('貼付 <b>文字</b>')
  await expect(body.locator('b, img')).toHaveCount(0)
  await body.evaluate((element) => {
    const transfer = new DataTransfer()
    transfer.setData('text/plain', 'ドロップ <em>文字</em>')
    transfer.setData('text/html', '<em>ドロップ文字</em>')
    const bounds = element.getBoundingClientRect()
    element.dispatchEvent(new DragEvent('drop', {
      bubbles: true, cancelable: true, dataTransfer: transfer,
      clientX: bounds.left + 20, clientY: bounds.top + 20,
    }))
  })
  await expect(body).toContainText('ドロップ <em>文字</em>')
  await expect(body.locator('b, em, img')).toHaveCount(0)
})

test('editor fields, toolbar, body and action footer remain usable at 1024px', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  const { panel, body } = await openEditor(page)
  await page.getByRole('button', { name: 'スプライトの技術を開く', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('スプライトの技術')
  await expect(body.locator('table')).toBeVisible()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toBeInViewport()
  await expect(panel.getByRole('toolbar', { name: '書式', exact: true })).toBeInViewport()
  await expect(panel.getByRole('button', { name: '元に戻す', exact: true })).toBeInViewport()
  await expect(panel.getByRole('button', { name: '保存', exact: true })).toBeInViewport()
  expect((await body.boundingBox())?.height ?? 0).toBeGreaterThan(80)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  await body.focus()
  await expect(body).toBeFocused()
  await page.screenshot({ path: testInfo.outputPath('editor-layout.png') })
})

test('a failed source refresh and its retry preserve every dirty field and the editable body', async ({ page }) => {
  let fail = false
  const requested = Promise.withResolvers<void>()
  const release = Promise.withResolvers<void>()
  await page.route('**/documents/sprite-settings.json*', async (route) => {
    if (route.request().resourceType() !== 'fetch') return route.continue()
    if (!fail) return route.fulfill({ json: settings })
    requested.resolve()
    await release.promise
    await route.fulfill({ status: 503 })
  })
  const { panel, body } = await openEditor(page)
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('本文の取得失敗でも残るタイトル')
  await panel.locator('summary:visible').filter({ hasText: /^文書情報$/ }).click()
  await panel.getByRole('textbox', { name: 'タグ', exact: true }).fill('保持するタグ')
  await panel.getByRole('textbox', { name: '概要', exact: true }).fill('保持する概要')
  await body.fill('本文の取得失敗でも残る仮本文')
  fail = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await requested.promise
  await expect(panel.getByRole('status')).toHaveText('読み込み中…')
  await expect(body).toHaveText('本文の取得失敗でも残る仮本文')
  release.resolve()
  await expect(panel.getByRole('alert')).toContainText('HTTP 503')
  await expect(page.locator('#doc-nav').getByRole('alert')).toHaveCount(0)
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('本文の取得失敗でも残るタイトル')
  await expect(panel.getByRole('textbox', { name: 'タグ', exact: true })).toHaveValue('保持するタグ')
  await expect(panel.getByRole('textbox', { name: '概要', exact: true })).toHaveValue('保持する概要')
  await body.fill('本文の取得失敗後にも入力できる仮本文')

  fail = false
  const retried = page.waitForResponse((response) => response.request().resourceType() === 'fetch'
    && response.url().includes('/documents/sprite-settings.json') && response.status() === 200)
  await panel.getByRole('button', { name: '本文を再試行', exact: true }).click()
  await retried
  await expect(panel.getByRole('status')).toHaveCount(0)
  await expect(panel.getByRole('alert')).toHaveCount(0)
  await expect(body).toHaveText('本文の取得失敗後にも入力できる仮本文')
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('本文の取得失敗でも残るタイトル')
  await expect(panel.getByRole('textbox', { name: 'タグ', exact: true })).toHaveValue('保持するタグ')
  await expect(panel.getByRole('textbox', { name: '概要', exact: true })).toHaveValue('保持する概要')
  await body.fill('再試行後も入力できる仮本文')
  await expect(body).toHaveText('再試行後も入力できる仮本文')
})

test('removing only the editor selection falls back to its book draft while the viewer keeps its page', async ({ page }) => {
  let removed = false
  const updated = structuredClone(book)
  updated.child_pages = [updated.child_pages[0]]
  await mockJson(page, 'books/sprite-ideas.json', () => removed ? updated : book)
  const { panel, body } = await openEditor(page)
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('先頭本にだけ属する仮タイトル')
  await body.fill('先頭本にだけ属する仮本文')
  await page.getByRole('tab', { name: 'Tab0 ビューア', exact: true }).click()
  await page.getByRole('button', { name: 'スプライトの生態を開く', exact: true }).click()
  const viewer = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの生態')
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('スプライトの文化')
  await panel.getByRole('textbox', { name: '文書タイトル', exact: true }).fill('文化にだけ属する仮タイトル')
  await body.fill('文化にだけ属する仮本文')
  removed = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(page.getByRole('button', { name: 'スプライト設定を開く', exact: true })).toHaveAttribute('aria-current', 'page')
  await expect(panel.getByRole('textbox', { name: '文書タイトル', exact: true })).toHaveValue('先頭本にだけ属する仮タイトル')
  await expect(body).toHaveText('先頭本にだけ属する仮本文')
  await expect(page.getByRole('button', { name: 'スプライトの文化を開く', exact: true })).toHaveCount(0)
  await page.getByRole('tab', { name: 'Tab0 ビューア', exact: true }).click()
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの生態')
  await expect(page.getByRole('button', { name: 'スプライトの生態を開く', exact: true })).toHaveAttribute('aria-current', 'page')
  await expect(viewer).not.toContainText('文化にだけ属する仮本文')
  await expect(viewer).not.toContainText('先頭本にだけ属する仮本文')
})

for (const dirty of [false, true]) {
  test(`a body_path change keeps the same ${dirty ? 'dirty' : 'pristine'} editor session and selection`, async ({ page }) => {
    let changed = false
    const updated = { ...book, body_path: 'documents/sprites-life.json' }
    await mockJson(page, 'books/sprite-ideas.json', () => changed ? updated : book)
    const { panel, body } = await openEditor(page)
    const host = await body.elementHandle()
    const title = panel.getByRole('textbox', { name: '文書タイトル', exact: true })
    await panel.locator('summary:visible').filter({ hasText: /^文書情報$/ }).click()
    const tags = panel.getByRole('textbox', { name: 'タグ', exact: true })
    const summary = panel.getByRole('textbox', { name: '概要', exact: true })
    if (dirty) {
      await title.fill('パスを変更しても保持するタイトル')
      await tags.fill('保持するタグ')
      await summary.fill('保持する概要')
      await body.fill('パスを変更しても保持する仮本文')
    }
    changed = true
    const loaded = page.waitForResponse((response) => response.request().resourceType() === 'fetch'
      && response.url().includes('/documents/sprites-life.json'))
    await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
    await loaded
    await expect(panel.getByRole('status')).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'スプライト設定を開く', exact: true }))
      .toHaveAttribute('aria-current', 'page')
    expect(await body.evaluate((element, original) => element === original, host)).toBe(true)
    if (dirty) {
      await expect(title).toHaveValue('パスを変更しても保持するタイトル')
      await expect(tags).toHaveValue('保持するタグ')
      await expect(summary).toHaveValue('保持する概要')
      await expect(body).toHaveText('パスを変更しても保持する仮本文')
      await panel.getByRole('button', { name: '元に戻す', exact: true }).click()
    }
    await expect(title).toHaveValue('スプライトの生態')
    await expect(tags).toHaveValue('')
    await expect(summary).toHaveValue('')
    await expect(body).toContainText('スプライトは森と水辺の境目を好みます。')
    await expect(panel.getByRole('button', { name: '元に戻す', exact: true })).toBeDisabled()
    await page.getByRole('tab', { name: 'Tab0 ビューア', exact: true }).click()
    await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
      .getByRole('heading', { level: 1 })).toHaveText('スプライトの生態')
  })
}

test('removing a body_path hides its draft and restoring a changed path reuses the same session', async ({ page }) => {
  let version: 'original' | 'removed' | 'restored' = 'original'
  const removed = structuredClone(book)
  delete removed.body_path
  const restored = { ...book, body_path: 'documents/sprites-culture.json' }
  await mockJson(page, 'books/sprite-ideas.json', () => version === 'original' ? book : version === 'removed' ? removed : restored)
  const { panel, body } = await openEditor(page)
  const host = await body.elementHandle()
  const title = panel.getByRole('textbox', { name: '文書タイトル', exact: true })
  await title.fill('パス復元まで保持するタイトル')
  await body.fill('パス復元まで保持する仮本文')
  version = 'removed'
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(panel.getByRole('status')).toHaveText('本文はまだ登録されていません。')
  await expect(body).toBeHidden()
  await expect(page.getByRole('button', { name: 'スプライト設定を開く', exact: true }))
    .toHaveAttribute('aria-current', 'page')
  version = 'restored'
  const loaded = page.waitForResponse((response) => response.request().resourceType() === 'fetch'
    && response.url().includes('/documents/sprites-culture.json'))
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await loaded
  await expect(panel.getByRole('status')).toHaveCount(0)
  expect(await body.evaluate((element, original) => element === original, host)).toBe(true)
  await expect(title).toHaveValue('パス復元まで保持するタイトル')
  await expect(body).toHaveText('パス復元まで保持する仮本文')
  await panel.getByRole('button', { name: '元に戻す', exact: true }).click()
  await expect(title).toHaveValue('スプライトの文化')
})
