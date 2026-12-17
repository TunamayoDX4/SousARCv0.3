import { expect } from '@playwright/test'
import { book, edit, entry, life, money, read, readerTabList, test, tree } from './editor-library.ts'

test('ツリーの明示選択だけをコピーし、タグ・入力欄・手動コピーを使い分ける', async ({ page, library }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText())
  const branch = entry(tree(page), 'スプライトの文化')
  await expect(branch).toHaveAccessibleDescription(/Ctrl\+C.*Command\+C.*リンクをコピー/)
  await branch.click()
  await expect(entry(tree(page), money.title)).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('Control+c')
  const path = 'sprite-owner/sousarc/sprites-ideas/sprites-culture'
  await expect.poll(clipboard).toBe(library.url + '/?read=' + encodeURIComponent(path))

  // Selecting an implicit descendant explicitly still leaves just one move root.
  await entry(tree(page), money.title).click({ modifiers: ['Control'] })
  await page.evaluate(() => navigator.clipboard.writeText('keep'))
  await page.evaluate(() => {
    window.addEventListener('keydown', event => {
      if (event.key === 'c') document.body.dataset.copyPrevented = String(event.defaultPrevented)
    })
  })
  await page.keyboard.press('Control+c')
  await expect(page.locator('body')).toHaveAttribute('data-copy-prevented', 'false')
  expect(await clipboard()).toBe('keep')

  await page.getByRole('button', { name: 'Tags', exact: true }).click()
  const tag = entry(page.getByRole('list', { name: 'タグ一覧' }), 'スプライトの設定')
  await tag.click()
  const tagKey = await tag.locator('..').getAttribute('data-entry-key')
  const header = await read(page, '/api/v1/document-header?key=' + tagKey, 'documentHeader')
  const tagUrl = library.url + '/?read=' + encodeURIComponent(header.breadcrumbs.map(c => c.segment).join('/'))
  await page.keyboard.press('Control+c')
  await expect.poll(clipboard).toBe(tagUrl)

  const input = page.getByRole('searchbox', { name: '検索語' })
  await input.fill('普通のコピー')
  await input.selectText()
  await input.press('Control+c')
  await expect.poll(clipboard).toBe('普通のコピー')
  await page.evaluate(() => {
    Object.defineProperty(navigator.clipboard, 'writeText', { value: async () => { throw Error('denied') } })
  })
  await tag.press('Control+c')
  const manual = page.getByRole('textbox', { name: 'コピー用の文書 URL' })
  await expect(manual).toHaveValue(tagUrl)
  await expect(manual).toBeFocused()
})

test('解決失敗時の文章保持と平文挿入、タブ切り替えによる処理の取り消し', async ({ page, library }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: library.url })
  await edit(page, '基本')
  const prose = page.locator('.richtext-body p').first()
  const before = await prose.textContent()
  const href = 'sarcdoc:' + life.key
  const route = '**/api/v1/document-header?key=' + life.key
  await page.evaluate(text => navigator.clipboard.writeText(text), href)
  await page.route(route, req => req.fulfill({ status: 403 }), { times: 2 })
  await prose.click()
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+ArrowRight')
  const selection = await page.evaluate(() => getSelection()?.toString())
  expect(selection).toBeTruthy()
  await page.keyboard.press('Control+v')
  await expect(page.locator('.editor-clipboard-notice')).toBeVisible()
  await expect(prose).toHaveText(before!)
  expect(await page.evaluate(() => getSelection()?.toString())).toBe(selection)
  await page.keyboard.press('End')
  await page.keyboard.press('Control+v')
  await expect(prose).toContainText(href)
  expect((await prose.textContent())?.replace(href, '')).toBe(before)
  await expect(prose.locator('a', { hasText: href })).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect(prose).toHaveText(before!)

  let release!: () => void
  const hold = new Promise<void>(resolve => { release = resolve })
  await page.route(route, async req => {
    await hold
    await req.continue()
  })
  const pending = page.waitForRequest(route, { timeout: 5000 })
  await page.keyboard.press('Control+v')
  const request = await pending
  const aborted = page.waitForEvent('requestfailed', { predicate: req => req === request, timeout: 5000 })
  try {
    await page.getByRole('button', { name: '新しいタブを開く' }).click()
    await aborted
  } finally { release() }
  await readerTabList(page).getByRole('tab', { name: book.title }).click()
  await expect(prose).toHaveText(before!)
})

test('同じURLの節移動で設定パネルから本文に戻り、削除済みの節を通知する', async ({ page, library }) => {
  const address = new URL('/', library.url)
  address.searchParams.set('read', 'sprite-owner/sousarc/sprites-ideas/sprites-culture/sprites-money')
  await page.goto(address.href)
  await edit(page)
  const body = page.locator('.richtext-body')
  await expect(body).toBeHidden()
  const heading = body.locator('[data-anchor="' + money.anchor + '"] > h2')
  const follow = () => page.evaluate(anchor => { location.hash = anchor }, money.anchor)
  await follow()
  await expect(heading).toBeInViewport()
  await expect(readerTabList(page).getByRole('tab', { name: money.title })).toHaveCount(1)
  await page.evaluate(() => {
    Object.defineProperty(navigator.clipboard, 'writeText', { value: async () => { throw Error('denied') } })
  })
  await heading.click({ button: 'right' })
  await page.getByRole('menuitem', { name: '見出しへのリンクをコピー', exact: true }).click()
  const manual = page.getByRole('textbox', { name: 'コピー用の文書 URL' })
  await expect(manual).toHaveValue(address.href + '#' + money.anchor)
  await expect(manual).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(manual).toHaveCount(0)

  await expect(body).toBeFocused()
  await expect.poll(() => heading.evaluate(node => node.contains(getSelection()?.anchorNode ?? null))).toBe(true)
  await page.keyboard.press('Home')
  await page.keyboard.press('Shift+End')
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe('交換札の仕組み')
  await page.keyboard.press('Backspace')
  await expect(heading).toHaveText('')
  await page.keyboard.press('Backspace')
  await expect(heading).toHaveCount(0)
  await page.evaluate(() => { location.hash = '' })
  await follow()
  await expect(page.getByRole('status').filter({ hasText: /見つかりません|移動できません/ })).toBeVisible()
  await expect(heading).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect(heading).toHaveCount(1)
  await expect(page.getByText(/リンク先の見出しや表が/)).toHaveCount(0)
  await heading.click({ position: { x: 18, y: 14 } })
  await page.keyboard.press('Home')
  await page.keyboard.insertText('下書き')
  await expect(heading).toContainText('下書き')
  await expect(page.getByText('端末に下書き保存済み')).toBeVisible()
  await page.reload()
  await expect(heading).toContainText('下書き')
  await expect(heading).toBeInViewport()
  await expect(readerTabList(page).getByRole('tab', { name: money.title })).toHaveCount(1)
})
