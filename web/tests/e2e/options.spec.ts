import { expect, type Locator } from '@playwright/test'
import {
  account, button, chooseAccountAction, downloadKeyFile, enterKeySecrets, heading, keyMethod,
  userMenuButton, userOptions,
} from './auth-helpers.ts'
import { article, edit, entry, life, owner, readerTabList, test, titleField, tree } from './editor-library.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1600, height: 960 } })

const profilePath = '/api/v1/auth/profile'
const displayName = (options: Locator) => options.getByRole('textbox', { name: '表示名', exact: true })
const moveHandle = (options: Locator) => button(options, 'ウィンドウを移動')

async function bounds(locator: Locator) {
  const box = await locator.boundingBox()
  if (!box) throw new Error('移動対象の位置を取得できませんでした')
  return box
}

async function drag(handle: Locator, endX: number, endY: number) {
  const { x, y, width, height } = await bounds(handle)
  const { mouse } = handle.page()
  await mouse.move(x + width / 2, y + height / 2)
  await mouse.down()
  await mouse.move(endX, endY, { steps: 8 })
  await mouse.up()
}

test('オプションを開いたまま閲覧と編集ができ、表示名の保存後も編集中の文書を保持する', async ({ page, library }) => {
  const trigger = userMenuButton(page)
  const options = userOptions(page)
  const name = displayName(options)
  const save = button(options, '保存')
  const close = button(options, '閉じる')
  const renamed = 'スプライトの観察者'
  const draft = '編集中のスプライトの生態'
  await chooseAccountAction(page, 'オプション')
  await expect(options).toBeVisible()
  await expect(options).not.toHaveAttribute('aria-modal', 'true')
  await expect(options.getByRole('heading', { name: 'プロフィール設定', exact: true })).toBeVisible()
  await expect(name).toHaveValue(owner)

  await entry(tree(page), life.title).dblclick()
  await expect(article(page, life.title).getByRole('heading', { level: 1 })).toBeInViewport()
  await expect(options).toBeVisible()
  await edit(page)
  const documentTitle = titleField(page)
  await expect(documentTitle).toHaveValue(life.title)
  await expect(documentTitle).toBeInViewport()
  await documentTitle.click({ position: { x: 8, y: 8 } })
  await page.keyboard.press('Control+a')
  await page.keyboard.insertText(draft)
  await expect(documentTitle).toBeFocused()
  await expect(documentTitle).toHaveValue(draft)
  await expect(options).toBeVisible()
  const activeTab = readerTabList(page).getByRole('tab', { selected: true })
  const tabId = await activeTab.getAttribute('id')
  expect(tabId).toBeTruthy()

  const releaseSave = Promise.withResolvers<void>()
  await page.route(library.url + profilePath, async route => {
    await releaseSave.promise
    await route.continue()
  }, { times: 1 })
  try {
    await name.fill(renamed)
    await save.click()
    await expect(save).toBeDisabled()
    await expect(close).toBeDisabled()
    await moveHandle(options).press('Escape')
    await expect(options).toBeVisible()
    await expect(trigger).toHaveAccessibleName(owner)
  } finally {
    releaseSave.resolve()
  }

  await expect(trigger).toHaveAccessibleName(renamed)
  await expect(options).toBeVisible()
  await expect(documentTitle).toHaveValue(draft)
  await expect(activeTab).toHaveAttribute('id', tabId!)
  await close.click()
  await expect(options).toBeHidden()
  await expect(trigger).toBeFocused()

  await page.reload()
  await expect(trigger).toHaveAccessibleName(renamed)
  await chooseAccountAction(page, 'ログアウト')
  await expect(heading(page, 'ログイン')).toBeVisible()
  await account(page).getByLabel('利用者 ID', { exact: true }).fill(owner)
  await button(account(page), 'ログイン').click()
  await expect(trigger).toHaveAccessibleName(renamed)
})

test('表示名の保存エラーを知らせ、入力とログイン中の表示名を保持する', async ({ page, library }) => {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  const name = displayName(options)
  const save = button(options, '保存')
  const alerts = page.getByRole('alert')
  const rejected = alerts.filter({ hasText: '入力内容を確認してください' })
  const disconnected = alerts.filter({ hasText: '通信に失敗しました' })
  const value = '保存を再試行する表示名'
  await name.fill(value)
  await page.route(library.url + profilePath, route => route.fulfill({
    status: 400, json: { error: 'invalid_request' },
  }), { times: 1 })
  await save.click()
  await expect(rejected).toBeVisible()
  await expect(name).toHaveValue(value)
  await expect(userMenuButton(page)).toHaveAccessibleName(owner)

  await page.route(library.url + profilePath, route => route.abort(), { times: 1 })
  await save.click()
  await expect(disconnected).toBeVisible()
  await expect(name).toHaveValue(value)
  await expect(userMenuButton(page)).toHaveAccessibleName(owner)
  await expect(save).toBeEnabled()
  await expect(button(options, '閉じる')).toBeEnabled()
  await save.click()
  await expect(userMenuButton(page)).toHaveAccessibleName(value)
  await expect(rejected.or(disconnected)).toHaveCount(0)
})

test('認証方法の追加からパスキーで再認証し、追加した鍵ファイルでログインできる', async ({ page, library }) => {
  const trigger = userMenuButton(page)
  await chooseAccountAction(page, '認証方法の追加')
  const options = userOptions(page)
  await expect(options).toBeVisible()
  await expect(options.getByRole('heading', { name: 'ログイン認証方式', exact: true })).toBeFocused()
  const reauthenticate = button(options, '再認証')
  await options.getByRole('radio', { name: 'パスキー', exact: true }).check()
  await reauthenticate.click()

  const enroll = '新しい認証器を追加'
  const key = await downloadKeyFile(options, enroll)
  await options.getByLabel('保存した鍵ファイル', { exact: true }).setInputFiles(key.keyPath)
  const [added] = await Promise.all([
    page.waitForResponse(library.url + '/api/v1/auth/credentials/finish'),
    button(options, enroll).click(),
  ])
  expect(added.ok()).toBe(true)
  await expect(page.getByRole('status').filter({ hasText: '認証器を追加しました' })).toBeVisible()

  await chooseAccountAction(page, 'ログアウト')
  const login = account(page)
  await expect(heading(page, 'ログイン')).toBeVisible()
  await login.getByLabel('利用者 ID', { exact: true }).fill(owner)
  await login.getByRole('radio', { name: keyMethod, exact: true }).check()
  await login.getByLabel('鍵ファイル', { exact: true }).setInputFiles(key.keyPath)
  await enterKeySecrets(login, key.passphrase, key.pin)
  await button(login, 'ログイン').click()
  await expect(trigger).toHaveAccessibleName(owner)
})

test('オプションをキーとポインターで移動し、390pxでも画面内に収まりEscapeで閉じられる', async ({ page, library: _library }) => {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  const move = moveHandle(options)
  const start = await bounds(options)
  await move.press('ArrowRight')
  await move.press('ArrowDown')
  await expect.poll(async () => (await bounds(options)).x).toBeGreaterThan(start.x)
  await expect.poll(async () => (await bounds(options)).y).toBeGreaterThan(start.y)

  const beforeDrag = await bounds(options)
  const handle = await bounds(move)
  await drag(move, handle.x + handle.width / 2 - 85, handle.y + handle.height / 2 + 70)
  await expect.poll(async () => (await bounds(options)).x).toBeLessThan(beforeDrag.x)
  await expect.poll(async () => (await bounds(options)).y).toBeGreaterThan(beforeDrag.y)

  await page.setViewportSize({ width: 390, height: 844 })
  await expect(options).toBeInViewport({ ratio: 1 })
  const narrow = await bounds(options)
  await drag(move, 388, 5)
  await expect.poll(async () => (await bounds(options)).y).toBeLessThan(narrow.y)
  await expect(options).toBeInViewport({ ratio: 1 })
  await expect(button(options, '閉じる')).toBeInViewport({ ratio: 1 })
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)

  await page.setViewportSize({ width: 390, height: 480 })
  await button(options, '認証設定').click()
  await options.getByRole('radio', { name: keyMethod, exact: true }).check()
  await expect.poll(async () => (await bounds(options)).height).toBeLessThan(380)
  await drag(move, 390, 478)
  await page.getByRole('searchbox').click()
  await expect(page.getByRole('searchbox')).toBeFocused()
  await expect(options).toBeVisible()
  await move.press('Escape')
  await expect(options).toBeHidden()
  await expect(userMenuButton(page)).toBeFocused()
})

test('項目の折りたたみと設定ページを個別に切り替え、見出しに移動してもプロフィールの下書きを保持する', async ({ page, library: _library }) => {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  const profile = options.getByRole('heading', { name: 'プロフィール設定', exact: true })
  await displayName(options).fill('書きかけの名前')
  await button(options, 'API設定を折りたたむ').click()
  await expect(profile).toBeVisible()
  await expect(button(options, '発行済APIトークン一覧')).toBeHidden()
  await button(options, 'API設定').click()
  await expect(options.getByRole('heading', { name: 'API設定', exact: true })).toBeFocused()
  await button(options, 'API設定を展開').click()
  await button(options, '発行済APIトークン一覧を折りたたむ').click()
  await expect(button(options, 'トークンごとの権限')).toBeHidden()
  await button(options, '発行済APIトークン一覧を展開').click()
  await button(options, 'トークンごとの権限').click()
  await expect(options.getByRole('heading', { name: 'トークンごとの権限', exact: true })).toBeFocused()
  await expect(options.getByRole('heading', { name: 'トークンごとの権限', exact: true })).toBeInViewport()
  await button(options, 'プロフィール設定').click()
  await expect(displayName(options)).toHaveValue('書きかけの名前')
})

test('設定ツリーから本文の見出しへスクロールし、同じ項目を選び直しても移動できる', async ({ page, library: _library }) => {
  await chooseAccountAction(page, 'オプション')
  const options = userOptions(page)
  const body = options.locator('.window-widget__body')
  const nav = options.getByRole('navigation', { name: 'ユーザオプションのカテゴリ' })
  await button(nav, 'API設定').click()
  const rootScroll = await page.evaluate(() => window.scrollY)

  for (const reducedMotion of ['no-preference', 'reduce'] as const) {
    await page.emulateMedia({ reducedMotion })
    for (const name of ['API検証', '発行済APIトークン一覧', 'API検証']) {
      const target = options.getByRole('heading', { name, exact: true })
      await button(nav, name).click()
      await expect(target).toBeFocused()
      await expect.poll(() => target.evaluate(heading => {
        const body = heading.closest('.window-widget__body')!
        const top = body.scrollTop + heading.getBoundingClientRect().top - body.getBoundingClientRect().top
          - parseFloat(getComputedStyle(body).paddingTop)
        const destination = Math.max(0, Math.min(top, body.scrollHeight - body.clientHeight))
        return Math.abs(body.scrollTop - destination)
      })).toBeLessThan(2)
      await expect(nav).toBeInViewport()
      expect(await page.evaluate(() => window.scrollY)).toBe(rootScroll)
    }
    await body.evaluate(element => element.scrollTo({ top: 0, behavior: 'instant' }))
    await button(nav, 'API検証').click()
    await expect.poll(() => body.evaluate(element => element.scrollTop)).toBeGreaterThan(0)
  }
})
