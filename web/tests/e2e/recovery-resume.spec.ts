import { expect, test, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { startHarness } from './harness.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
const owner = 'sprite-owner'
const account = (page: Page) => page.getByRole('region', { name: 'アカウント', exact: true })
const heading = (page: Page, name: string) => page.getByRole('heading', { name, exact: true })
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const recoveryCodes = (page: Page) => page.getByRole('region', { name: '復旧コード', exact: true })
const credentialsStart = '**/api/v1/auth/credentials/start'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

async function enablePasskey(page: Page) {
  const session = await page.context().newCDPSession(page)
  await session.send('WebAuthn.enable')
  const { authenticatorId } = await session.send('WebAuthn.addVirtualAuthenticator', { options: {
    protocol: 'ctap2', transport: 'usb', hasResidentKey: true, hasUserVerification: true,
    isUserVerified: true, automaticPresenceSimulation: true,
  } })
  return () => session.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId })
}

async function mailToken(harness: Harness, previous: string[] = []) {
  const newMail = async () => (await harness.mailFiles()).find(
    name => name.endsWith('.eml') && !previous.includes(name),
  )
  await expect.poll(async () => Boolean(await newMail())).toBe(true)
  const mail = await readFile(join(harness.maildir, (await newMail())!))
  const body = execFileSync('python3', ['-c', `
import email
import email.policy
import sys

message = email.message_from_binary_file(sys.stdin.buffer, policy=email.policy.default)
print(message.get_body(preferencelist=('plain',)).get_content(), end='')
`], { input: mail, encoding: 'utf8', stdio: ['pipe', 'pipe', 'ignore'] })
  const token = /^確認値\r?\n([A-Za-z0-9_-]{43})\s*$/m.exec(body)?.[1]
  if (!token) throw new Error('メール確認値を読み取れませんでした')
  return token
}

async function fillSecret(page: Page, label: string, value: string) {
  const field = account(page).getByLabel(label, { exact: true })
  await expect(field).toBeEditable()
  // Do not include the value in action logs on failure.
  await field.evaluate((input: HTMLInputElement, secret) => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
    set?.call(input, secret)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  }, value)
}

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
  await fillSecret(page, 'メール確認値', await mailToken(harness, previous))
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
    await fillSecret(page, 'メール確認値', token)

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
    await button(page, 'ログアウト').click()
    const previous = await harness.mailFiles()
    await button(page, 'アカウントを復旧').click()
    await account(page).getByLabel('利用者 ID').fill(owner)
    await button(page, '復旧を開始').click()
    await account(page).getByLabel('メールアドレス').fill(`${owner}@example.test`)
    await button(page, '復旧メールを送信').click()
    await fillSecret(page, 'メール確認値', await mailToken(harness, previous))
    await fillSecret(page, '復旧コード', code)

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
    await nav.getByRole('button', { name: 'スプライトの生態 sprites-life', exact: true }).click()
    const body = heading(page, '住まいと食べ物')
    await expect(body).toBeVisible()

    const me = harness.url + '/api/v1/auth/me'
    const checked = page.waitForResponse(me)
    await page.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })))
    const response = await checked
    expect(response.status()).toBe(200)
    await response.finished()
    await expect(body).toBeVisible()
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
    await expect(recoveryCodes(page)).toHaveCount(0)

    const logout = await page.request.post(harness.url + '/api/v1/auth/logout', {
      headers: { Origin: harness.url, 'X-SousARC-CSRF': '1' }, data: {},
    })
    expect(logout.status()).toBe(200)
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
    await expect(heading(page, 'ログイン')).toBeVisible()
    await expect(nav).toHaveCount(0)
  } finally {
    seeded.resolve()
    await other.close()
    await harness.close()
  }
})
