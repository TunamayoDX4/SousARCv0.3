import { expect, test, type Page } from '@playwright/test'
import { startHarness } from './harness.ts'
import { account, button, chooseAccountAction, enablePasskey, fillSecret, heading, mailToken, recoveryCodes } from './auth-helpers.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
const owner = 'sprite-owner'
const credentialsStart = '**/api/v1/auth/credentials/start'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

async function startRegistration(page: Page, harness: Harness, id: string) {
  await page.goto(harness.url)
  const removePasskey = await enablePasskey(page)
  await button(page, '新規登録').click()
  await account(page).getByLabel('利用者 ID').fill(id)
  await account(page).getByLabel('表示名').fill(id)
  await account(page).getByLabel('メールアドレス').fill(`${id}@example.test`)
  await button(page, '確認メールを送信').click()
  await expect(heading(page, '登録メールを確認')).toBeVisible()
  return removePasskey
}

async function register(page: Page, harness: Harness, id: string) {
  const previous = await harness.mailFiles()
  const removePasskey = await startRegistration(page, harness, id)
  await fillSecret(account(page), 'メール確認値', await mailToken(harness, previous))
  await button(page, 'メールを確認').click()
  await button(page, '認証器を登録').click()
  await expect(recoveryCodes(page)).toBeVisible()
  return removePasskey
}

test('登録メールの応答を失っても、サーバーが確認済みの手続きだけを再開する', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await startRegistration(page, harness, owner)
    const token = await mailToken(harness)
    await fillSecret(account(page), 'メール確認値', token)

    const verify = '**/api/v1/auth/register/email'
    await page.route(verify, route => route.abort(), { times: 1 })
    await button(page, 'メールを確認').click()
    await expect(account(page).getByRole('alert')).toContainText('通信に失敗しました')
    await expect(heading(page, '登録メールを確認')).toBeVisible()
    await expect(button(page, '認証器を登録')).toHaveCount(0)

    const committed = Promise.withResolvers<number>()
    await page.route(verify, async route => {
      const response = await route.fetch()
      await route.abort()
      committed.resolve(response.status())
    }, { times: 1 })
    await button(page, 'メールを確認').click()
    expect(await committed.promise).toBe(200)
    await expect(heading(page, '認証器の登録')).toBeVisible()
    expect((await page.request.get(harness.url + '/api/v1/auth/me')).status()).toBe(401)
    await button(page, '認証器を登録').click()
    await expect(recoveryCodes(page)).toBeVisible()
  } finally {
    await harness.close()
  }
})

test('復旧確認後に通信が途絶えても、再読込してコードを使わずに再登録できる', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    const removePasskey = await register(page, harness, owner)
    const code = await recoveryCodes(page).locator('code').first().textContent()
    if (!code) throw new Error('復旧コードを読み取れませんでした')
    await harness.seed(owner)
    await chooseAccountAction(page, 'ログアウト')
    const previous = await harness.mailFiles()
    await button(page, 'アカウントを復旧').click()
    await account(page).getByLabel('利用者 ID').fill(owner)
    await button(page, '復旧を開始').click()
    await account(page).getByLabel('メールアドレス').fill(`${owner}@example.test`)
    await button(page, '復旧メールを送信').click()
    await fillSecret(account(page), 'メール確認値', await mailToken(harness, previous))
    await fillSecret(account(page), '復旧コード', code)

    const committed = Promise.withResolvers<number>()
    await page.route('**/api/v1/auth/recovery/verify', async route => {
      const response = await route.fetch()
      await route.abort()
      committed.resolve(response.status())
    }, { times: 1 })
    await page.route(credentialsStart, route => route.abort())
    await button(page, '復旧を確認').click()
    expect(await committed.promise).toBe(200)
    await expect(account(page).getByRole('alert')).toContainText('通信に失敗しました')
    await page.reload()
    await expect(heading(page, '復旧を確認')).toBeVisible()
    await expect(recoveryCodes(page)).toHaveCount(0)

    await page.unroute(credentialsStart)
    await page.reload()
    await expect(heading(page, '認証器の再登録')).toBeVisible()
    expect((await page.request.get(harness.url + '/api/v1/auth/me')).status()).toBe(401)
    await removePasskey()
    await enablePasskey(page)
    await button(page, '新しい認証器を再登録').click()
    await expect(recoveryCodes(page)).toBeVisible()
    await expect(heading(page, 'スプライトの設定')).toBeVisible()
  } finally {
    await harness.close()
  }
})

test('タブ復帰で同じ利用者の表示を保ち、利用者の変更やログアウトで片付ける', async ({ page, browser }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  const other = await browser.newContext({ ignoreHTTPSErrors: true })
  const seeded = Promise.withResolvers<void>()
  try {
    await page.route('**/api/v1/workshops', async route => {
      await seeded.promise
      await route.continue()
    }, { times: 1 })
    await register(page, harness, owner)
    await harness.seed(owner)
    seeded.resolve()
    const nav = page.getByRole('navigation', { name: '文書ナビゲーション' })
    await nav.getByRole('button', { name: 'スプライトの生態 sprites-life', exact: true }).dblclick()
    const body = heading(page, '住まいと食べ物')
    await expect(body).toBeVisible()
    const tabs = page.getByRole('tablist', { name: '閲覧タブ' }).getByRole('tab')
    await button(page, '新しいタブを開く').click()
    await tabs.first().click()
    await expect(body).toBeVisible()

    const me = harness.url + '/api/v1/auth/me'
    const checked = page.waitForResponse(me)
    await page.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })))
    const response = await checked
    expect(response.status()).toBe(200)
    await response.finished()
    await expect(body).toBeVisible()
    await expect(tabs).toHaveCount(2)
    await expect(recoveryCodes(page)).toBeVisible()

    const otherPage = await other.newPage()
    await register(otherPage, harness, 'other-account')
    await page.bringToFront()
    // Change the browser session without sending a BroadcastChannel message.
    await page.context().clearCookies()
    await page.context().addCookies(await other.cookies(harness.url))
    await page.evaluate(() => window.dispatchEvent(new Event('focus')))
    await expect(page.getByText('other-account', { exact: true })).toBeVisible()
    await expect(body).toHaveCount(0)
    await expect(tabs).toHaveCount(1)
    await expect(tabs.first()).toHaveAccessibleName('新しいタブ')
    await expect(recoveryCodes(page)).toHaveCount(0)

    const logout = await page.request.post(harness.url + '/api/v1/auth/logout', {
      headers: { Origin: harness.url, 'X-SousARC-CSRF': '1' }, data: {},
    })
    expect(logout.status()).toBe(200)
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
    await expect(heading(page, 'ログイン')).toBeVisible()
    await expect(nav).toHaveCount(0)
    expect(await page.evaluate(() => ['sousarc.reader.tabs.v1', 'sousarc.reader.tabs.v2']
      .map(key => sessionStorage.getItem(key)))).toEqual([null, null])
  } finally {
    seeded.resolve()
    await other.close()
    await harness.close()
  }
})
