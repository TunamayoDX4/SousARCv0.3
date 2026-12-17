import { expect, test as base } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { article, book, edit, form, money, owner, register } from './editor-library.ts'
import { startHarness } from './harness.ts'

const test = base.extend({
  page: async ({ browserName, page, playwright }, use, info) => {
    const library = await startHarness(info.project.name === 'postgresql' ? 'postgresql' : 'fjall', { emailDelivery: false })
    try {
      // Only passkey registration needs CDP. Keep the temporary session in memory.
      if (browserName === 'chromium') {
        await register(page, library.url, owner)
      } else {
        const chromium = await playwright.chromium.launch()
        try {
          const setup = await chromium.newPage({ ignoreHTTPSErrors: true })
          await register(setup, library.url, owner)
          await page.context().addCookies(await setup.context().cookies())
        } finally {
          await chromium.close()
        }
      }
      await library.seed(owner)
      await page.goto(library.url)
      await expect(article(page, book.title)).toHaveAttribute('aria-busy', 'false')
      await edit(page, '基本')
      await use(page)
    } finally {
      await library.close()
    }
  },
})

test.use({ ignoreHTTPSErrors: true, trace: 'off', screenshot: 'off', video: 'off' })

test('検索の中断と再試行、見出しの再確認、狭幅でのリンク挿入と取り消し', async ({ page }, info) => {
  const editor = form(page)
  const body = editor.getByRole('textbox', { name: '本文', exact: true })
  const paragraph = body.locator('p').first()
  const before = await paragraph.innerHTML()
  await paragraph.click()
  await page.keyboard.press('End')
  await button(editor, '内部リンク').click()
  const dialog = page.getByRole('dialog', { name: 'リンクの編集' })
  const search = dialog.getByRole('searchbox', { name: 'リンク先を検索' })
  await expect(search).toBeFocused()
  await expect(dialog).toHaveAttribute('aria-modal', 'true')
  const candidate = dialog.getByRole('button', { name: /スプライトの通貨/ })
  await expect(candidate).toBeVisible()
  await dialog.screenshot({ path: info.outputPath('browse.png') })
  const searchPosition = (await search.boundingBox())?.y
  await page.route('**/api/v1/search', route => route.fulfill({ status: 503 }), { times: 1 })
  await search.fill('交換札')
  await expect(dialog.getByRole('alert')).toContainText('リンク先を検索できませんでした')
  await button(dialog, '再試行').click()
  await expect(candidate).toBeVisible()
  const slow = Promise.withResolvers<void>()
  const started = page.waitForRequest('**/api/v1/search')
  await page.route('**/api/v1/search', async route => {
    await slow.promise
    await route.fulfill({ json: { hits: [], incomplete: false } })
  }, { times: 1 })
  await search.fill('遅い検索')
  await started
  try {
    await search.fill('交換札')
    await expect(candidate).toBeVisible()
  } finally { slow.resolve() }
  await dialog.screenshot({ path: info.outputPath('search.png') })
  expect((await search.boundingBox())?.y).toBe(searchPosition)
  await candidate.click()
  const heading = dialog.getByRole('treeitem', { name: /交換札の仕組み/ })
  await expect(heading).toBeVisible()
  await dialog.screenshot({ path: info.outputPath('outline.png') })

  // A visible heading can disappear between opening the outline and choosing it.
  await page.route('**/api/v1/documents/' + money.key, route => route.fulfill({ status: 204 }), { times: 1 })
  await heading.click()
  await expect(dialog.getByRole('alert')).toContainText('リンク先を確認できませんでした')
  expect(await paragraph.innerHTML()).toBe(before)
  await page.setViewportSize({ width: 360, height: 540 })
  await expect(button(dialog, '閉じる')).toBeInViewport()
  expect(await dialog.locator('.window-widget__body').evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true)
  await button(dialog, '再試行').click()
  await expect(dialog).toBeHidden()
  await expect(body).toBeFocused()
  const link = paragraph.getByRole('link', { name: money.title, exact: true })
  await expect(link).toHaveAttribute('href', 'sarcdoc:' + money.key + '#' + money.anchor)
  await page.keyboard.press('Control+z')
  await expect.poll(() => paragraph.innerHTML()).toBe(before)
})

test('権限エラーと確認中の閉じる操作では選択した本文を書き換えない', async ({ page }) => {
  const body = form(page).getByRole('textbox', { name: '本文', exact: true })
  const paragraph = body.locator('p').first()
  const before = await paragraph.innerHTML()
  await paragraph.click()
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+ArrowRight')
  const selected = await page.evaluate(() => getSelection()?.toString())
  expect(selected).toBeTruthy()
  await button(form(page), '内部リンク').click()
  const dialog = page.getByRole('dialog', { name: 'リンクの編集' })
  const search = dialog.getByRole('searchbox', { name: 'リンク先を検索' })
  await search.fill('入力途中')
  await search.press('Escape')
  await expect(dialog).toBeHidden()
  await expect(body).toBeFocused()
  expect(await page.evaluate(() => getSelection()?.toString())).toBe(selected)
  await button(form(page), '内部リンク').click()
  await dialog.getByRole('button', { name: /スプライトの通貨/ }).click()
  const route = '**/api/v1/document-header?key=' + money.key
  await page.route(route, request => request.fulfill({ status: 403 }), { times: 1 })
  await button(dialog, '文書全体').click()
  await expect(dialog.getByRole('alert')).toBeVisible()
  const release = Promise.withResolvers<void>()
  await page.route(route, async request => {
    await release.promise
    await request.continue()
  }, { times: 1 })
  const start = page.waitForRequest(route)
  await button(dialog, '再試行').click()
  await start
  try {
    await button(dialog, '閉じる').click()
    await expect(body).toBeFocused()
  } finally { release.resolve() }
  expect(await page.evaluate(() => getSelection()?.toString())).toBe(selected)
  expect(await paragraph.innerHTML()).toBe(before)
})
