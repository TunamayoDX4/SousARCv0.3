import { expect, test, type Locator, type Page } from '@playwright/test'
import {
  account, button, chooseAccountAction, downloadKeyFile, enablePasskey, enterKeySecrets,
  fillSecret, keyMethod, saveRecoveryCodes, userMenuButton, userOptions,
} from './auth-helpers.ts'
import { startHarness } from './harness.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

const userId = 'security-key-test'
const securityKey = 'セキュリティキー（USB・NFC など）'
const path = (page: Page, name: string) => new URL('/api/v1/auth/' + name, page.url()).href

async function externalKey(page: Page, transport: 'usb' | 'nfc', presence = true) {
  const session = await page.context().newCDPSession(page)
  await session.send('WebAuthn.enable')
  const key = await session.send('WebAuthn.addVirtualAuthenticator', { options: {
    protocol: 'ctap2', transport, hasResidentKey: false, hasUserVerification: true,
    isUserVerified: true, automaticPresenceSimulation: presence,
  } })
  return {
    allow: () => session.send('WebAuthn.setAutomaticPresenceSimulation', { ...key, enabled: true }),
    remove: () => session.send('WebAuthn.removeVirtualAuthenticator', key),
  }
}

async function register(page: Page, url: string) {
  await page.goto(url)
  await button(page, '新規登録').click()
  await account(page).getByLabel('利用者 ID').fill(userId)
  await account(page).getByLabel('表示名').fill(userId)
  await button(account(page), '認証器の登録へ').click()
}

async function chooseKey(form: Locator) {
  await form.getByRole('radio', { name: securityKey, exact: true }).check()
  await expect(form.locator('input[type=password],input[type=file]')).toHaveCount(0)
  await expect(form.getByText(/キーの PIN は OS/)).toBeVisible()
}

async function verifyStep(
  form: Locator, label: string, step: 'credentials' | 'login' | 'reauth', count: number,
  { status = 200, excluded }: { status?: number; excluded?: string } = {},
) {
  const page = form.page()
  await chooseKey(form)
  const [start, finish] = await Promise.all([
    page.waitForResponse(path(page, step + '/start')),
    page.waitForResponse(path(page, step + '/finish')),
    button(form, label).click(),
  ])
  expect(start.status()).toBe(200)
  expect(finish.status()).toBe(status)
  const { method, publicKey } = await start.json()
  const proof = finish.request().postDataJSON().proof
  expect(method).toBe('webauthn')
  expect(Object.keys(proof).sort()).toEqual(['credential', 'method'])
  expect(proof.method).toBe('webauthn')
  expect(proof.credential.authenticatorAttachment).toBe('cross-platform')
  const response = proof.credential.response
  expect(Buffer.from(response.authenticatorData, 'base64url')[32] & 5).toBe(5)
  if (step === 'credentials') {
    expect(publicKey.pubKeyCredParams).toEqual([{ type: 'public-key', alg: -7 }])
    expect(publicKey.authenticatorSelection.userVerification).toBe('required')
    expect(publicKey.authenticatorSelection.residentKey).toBe('discouraged')
    expect(publicKey.excludeCredentials?.length ?? 0).toBe(count)
    if (excluded) expect(publicKey.excludeCredentials.some((c: { id: string }) => c.id === excluded)).toBe(true)
    expect(response.publicKeyAlgorithm).toBe(-7)
  } else {
    expect(publicKey.userVerification).toBe('required')
    expect(publicKey.allowCredentials.length).toBe(count)
    expect(Boolean(response.userHandle)).toBe(false)
  }
  return proof.credential.id as string
}

async function signedIn(page: Page) {
  await expect(userMenuButton(page)).toBeVisible()
  const me = await page.request.get(path(page, 'me'))
  expect(me.status()).toBe(200)
  expect((await me.json()).id).toBe(userId)
}

async function logout(page: Page) {
  await chooseAccountAction(page, 'ログアウト')
  await account(page).getByLabel('利用者 ID').fill(userId)
  expect((await page.request.get(path(page, 'me'))).status()).toBe(401)
}

test('外付けキーの中止と再試行、登録、再認証、予備キーの追加と再起動後のログイン', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  try {
    const first = await externalKey(page, 'usb', false)
    const form = account(page)
    await register(page, harness.url)
    await chooseKey(form)
    let finishes = 0
    page.on('request', request => {
      if (request.url().endsWith('/api/v1/auth/credentials/finish')) finishes++
    })
    await Promise.all([
      page.waitForResponse(path(page, 'credentials/start')),
      button(form, '認証器を登録').click(),
    ])
    await button(form, 'キーの操作を中止').click()
    await expect(form.getByRole('alert')).toContainText('操作を中止しました')
    expect(finishes).toBe(0)
    expect((await page.request.get(path(page, 'me'))).status()).toBe(401)
    await first.allow()
    const original = await verifyStep(form, '認証器を登録', 'credentials', 0, { status: 201 })
    expect(finishes).toBe(1)
    await saveRecoveryCodes(page)
    await signedIn(page)
    await logout(page)
    // Observe the DOM at dispatch time, before a later render can hide the button.
    const cancellable = await page.evaluateHandle(() => {
      const send = window.fetch
      let offered: boolean | undefined
      window.fetch = (input, init) => {
        if (input === '/api/v1/auth/login/finish') {
          offered = [...document.querySelectorAll('button:enabled')].some(b => b.textContent === 'キーの操作を中止')
          window.fetch = send
        }
        return send(input, init)
      }
      return () => offered
    })
    expect(await verifyStep(form, 'ログイン', 'login', 1) === original).toBe(true)
    expect(await cancellable.evaluate(read => read())).toBe(false)
    await cancellable.dispose()
    await signedIn(page)
    await chooseAccountAction(page, '認証方法の追加')
    const options = userOptions(page)
    await verifyStep(options, '再認証', 'reauth', 1)
    await first.remove()
    await externalKey(page, 'nfc')
    const backup = await verifyStep(options, '新しい認証器を追加', 'credentials', 1, { excluded: original })
    expect(backup !== original).toBe(true)
    await expect(page.getByRole('status').filter({ hasText: '認証器を追加しました' })).toBeVisible()
    await logout(page)
    await Promise.all([harness.waitForServerExit(), harness.restart()])
    expect(await verifyStep(form, 'ログイン', 'login', 2) === backup).toBe(true)
    await signedIn(page)
  } finally {
    await harness.close()
  }
})

for (const method of ['パスキー', keyMethod]) {
  test(`${method}で再認証し、外付けキーを追加してログインできる`, async ({ page }, info) => {
    const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
    try {
      const form = account(page)
      const remove = method === 'パスキー' ? await enablePasskey(page) : undefined
      await register(page, harness.url)
      const file = method === keyMethod ? await downloadKeyFile(form, '認証器を登録') : undefined
      if (file) await form.getByLabel('保存した鍵ファイル', { exact: true }).setInputFiles(file.keyPath)
      await button(form, '認証器を登録').click()
      await saveRecoveryCodes(page)
      await chooseAccountAction(page, '認証方法の追加')
      const options = userOptions(page)
      await options.getByRole('radio', { name: method, exact: true }).check()
      if (file) {
        await options.getByLabel('鍵ファイル', { exact: true }).setInputFiles(file.keyPath)
        await enterKeySecrets(options, file.passphrase, file.pin)
      }
      await button(options, '再認証').click()
      await expect(button(options, '新しい認証器を追加')).toBeVisible()
      await remove?.()
      await externalKey(page, 'usb')
      const added = await verifyStep(options, '新しい認証器を追加', 'credentials', file ? 0 : 1)
      await expect(page.getByRole('status').filter({ hasText: '認証器を追加しました' })).toBeVisible()
      await logout(page)
      expect(await verifyStep(form, 'ログイン', 'login', file ? 1 : 2) === added).toBe(true)
      await signedIn(page)
    } finally {
      await harness.close()
    }
  })
}

test('復旧後は新しい外付けキーだけが候補になり、復旧コードも更新される', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  try {
    const form = account(page)
    const first = await externalKey(page, 'usb')
    await register(page, harness.url)
    const original = await verifyStep(form, '認証器を登録', 'credentials', 0, { status: 201 })
    const codes = await saveRecoveryCodes(page)
    await logout(page)
    await first.remove()
    await button(page, 'アカウントを復旧').click()
    await form.getByLabel('利用者 ID').fill(userId)
    await button(form, '復旧を開始').click()
    await fillSecret(form, '復旧コード', codes[0])
    await button(form, '復旧を確認').click()
    await externalKey(page, 'usb')
    // Until replacement commits the old key must still be excluded from registration.
    const replacement = await verifyStep(form, '新しい認証器を再登録', 'credentials', 1, { excluded: original })
    expect(replacement !== original).toBe(true)
    const fresh = await saveRecoveryCodes(page)
    expect(fresh.every(code => !codes.includes(code))).toBe(true)
    await signedIn(page)
    await logout(page)
    expect(await verifyStep(form, 'ログイン', 'login', 1) === replacement).toBe(true)
    await signedIn(page)
  } finally {
    await harness.close()
  }
})
