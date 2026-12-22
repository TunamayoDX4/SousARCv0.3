import { expect, test, type Page, type Response } from '@playwright/test'
import {
  account, button, chooseAccountAction, downloadKeyFile, enablePasskey, enterKeySecrets, fillSecret,
  heading, keyMethod, mailToken, saveRecoveryCodes,
} from './auth-helpers.ts'
import { startHarness } from './harness.ts'

const registerAuthenticator = '認証器を登録'
const replaceAuthenticator = '新しい認証器を再登録'
type KeyFile = Awaited<ReturnType<typeof downloadKeyFile>>
type User = { key: string; id: string; display_name: string }

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

function authUrl(page: Page, path: string) {
  return new URL('/api/v1/auth/' + path, page.url()).href
}

async function submit(page: Page, label: string, path: string) {
  const [response] = await Promise.all([
    page.waitForResponse(authUrl(page, path)),
    button(account(page), label).click(),
  ])
  return response
}

async function expectInvalidProof(response: Response) {
  expect(response.status()).toBe(401)
  expect((await response.json()).error).toBe('invalid_proof')
}

async function expectDelivery(page: Page, enabled: boolean) {
  const response = await page.request.get(authUrl(page, 'options'))
  expect(response.status()).toBe(200)
  expect(await response.json()).toEqual({ batch_export_enabled: false, email_delivery_enabled: enabled, api_verifier_protocols: ['http', 'mcp'] })
}

async function signedInUser(page: Page, id: string): Promise<User> {
  await expect(page.getByRole('region', { name: 'アカウント操作', exact: true })).toBeVisible()
  const me = await page.request.get(authUrl(page, 'me'))
  expect(me.status()).toBe(200)
  const user: User = await me.json()
  expect(user.id).toBe(id)
  return user
}

async function logout(page: Page) {
  await chooseAccountAction(page, 'ログアウト')
  await expect(heading(page, 'ログイン')).toBeVisible()
  expect((await page.request.get(authUrl(page, 'me'))).status()).toBe(401)
}

async function login(page: Page, id: string, key?: KeyFile) {
  const form = account(page)
  await form.getByLabel('利用者 ID').fill(id)
  await form.getByRole('radio', { name: key ? keyMethod : 'パスキー', exact: true }).check()
  if (key) {
    await form.getByLabel('鍵ファイル', { exact: true }).setInputFiles(key.keyPath)
    await enterKeySecrets(form, key.passphrase, key.pin)
  }
  await button(form, 'ログイン').click()
  return signedInUser(page, id)
}

async function startRegistration(page: Page, id: string) {
  await button(page, '新規登録').click()
  await account(page).getByLabel('利用者 ID').fill(id)
  await account(page).getByLabel('表示名').fill(id)
}

async function startRegistrationWithoutEmail(page: Page, id: string) {
  await startRegistration(page, id)
  await expect(account(page).getByLabel('メールアドレス', { exact: true })).toHaveCount(0)
  const response = await submit(page, '認証器の登録へ', 'register/start')
  expect(response.status()).toBe(202)
  expect((await response.json()).next_step).toBe('register_credential')
  await expect(heading(page, '認証器の登録')).toBeVisible()
}

async function enrollPasskey(page: Page, label: string) {
  await account(page).getByRole('radio', { name: 'パスキー', exact: true }).check()
  await button(account(page), label).click()
}

async function enrollKeyFile(page: Page, label: string) {
  const form = account(page)
  const key = await downloadKeyFile(form, label)
  await form.getByLabel('保存した鍵ファイル', { exact: true }).setInputFiles(key.keyPath)
  await button(form, label).click()
  return key
}

async function openRecovery(page: Page, id: string) {
  await button(page, 'アカウントを復旧').click()
  await account(page).getByLabel('利用者 ID').fill(id)
}

async function startCodeRecovery(page: Page, id: string, enabled: boolean) {
  await openRecovery(page, id)
  const form = account(page)
  const codeMethod = form.getByLabel('メールなしで登録した方', { exact: true })
  if (enabled) await codeMethod.check()
  else await expect(codeMethod).toHaveCount(0)
  const response = await submit(page, '復旧を開始', 'recovery/start')
  expect(response.status()).toBe(200)
  const data = await response.json()
  expect(data.next_step).toBe('recovery_code')
  expect(Object.hasOwn(data, 'email_hint')).toBe(false)
  await expect(form.getByLabel('復旧コード', { exact: true })).toBeEditable()
  await expect(form.getByLabel('メール確認値', { exact: true })).toHaveCount(0)
}

async function verifyRecovery(page: Page, code: string) {
  await fillSecret(account(page), '復旧コード', code)
  return submit(page, '復旧を確認', 'recovery/verify')
}

test('SMTPなしの既定設定でパスキーログインとコードのみの鍵交換が成立する', async ({ page, browser }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  const recoveryPages: Page[] = []
  try {
    const id = 'no-mail-passkey'
    await page.goto(harness.url)
    await expectDelivery(page, false)
    await enablePasskey(page)
    await startRegistrationWithoutEmail(page, id)
    await enrollPasskey(page, registerAuthenticator)
    const originalCodes = await saveRecoveryCodes(page)
    const [code, unusedCode] = originalCodes
    const original = await signedInUser(page, id)
    await logout(page)
    expect(await login(page, id)).toEqual(original)

    // Each contender has its own pre cookie and recovery flow for the same code.
    const first = await browser.newPage({ ignoreHTTPSErrors: true })
    recoveryPages.push(first)
    const second = await browser.newPage({ ignoreHTTPSErrors: true })
    recoveryPages.push(second)
    for (const contender of recoveryPages) {
      await contender.goto(harness.url)
      await startCodeRecovery(contender, id, false)
    }
    const wrongCode = (code[0] === 'A' ? 'B' : 'A') + code.slice(1)
    await expectInvalidProof(await verifyRecovery(first, wrongCode))
    await expect(account(first).getByRole('alert')).toBeVisible()
    await expect(heading(first, '認証器の再登録')).toHaveCount(0)

    const [firstResponse, secondResponse] = await Promise.all([
      verifyRecovery(first, code), verifyRecovery(second, code),
    ])
    expect([firstResponse.status(), secondResponse.status()].sort()).toEqual([200, 401])
    const firstSucceeded = firstResponse.status() === 200
    const [winner, loser] = firstSucceeded ? [first, second] : [second, first]
    await expectInvalidProof(firstSucceeded ? secondResponse : firstResponse)
    await expect(account(loser).getByRole('alert')).toBeVisible()
    await expect(heading(winner, '認証器の再登録')).toBeVisible()
    expect((await winner.request.get(authUrl(winner, 'me'))).status()).toBe(401)

    const replacement = await enrollKeyFile(winner, replaceAuthenticator)
    const newCodes = await saveRecoveryCodes(winner)
    expect(newCodes.every(newCode => !originalCodes.includes(newCode))).toBe(true)
    expect(await signedInUser(winner, id)).toEqual(original)
    expect((await page.request.get(authUrl(page, 'me'))).status()).toBe(401)
    await page.reload()
    await account(page).getByLabel('利用者 ID').fill(id)
    await expectInvalidProof(await submit(page, 'ログイン', 'login/start'))
    await expect(account(page).getByRole('alert')).toBeVisible()

    await button(loser, 'ログインに戻る').click()
    await startCodeRecovery(loser, id, false)
    await expectInvalidProof(await verifyRecovery(loser, unusedCode))
    await logout(winner)
    expect(await login(winner, id, replacement)).toEqual(original)
    expect(await harness.mailFiles()).toEqual([])
  } finally {
    try {
      await Promise.all(recoveryPages.map(contender => contender.close()))
    } finally {
      await harness.close()
    }
  }
})

test('同じDBで配送を切り替えても登録時のメール確認要否が復旧に適用される', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  try {
    const withoutEmail = 'no-mail-key-file'
    const withEmail = 'confirmed-mail'
    const email = `${withEmail}@example.test`
    await page.goto(harness.url)
    await startRegistrationWithoutEmail(page, withoutEmail)
    const originalKey = await enrollKeyFile(page, registerAuthenticator)
    const [noEmailCode] = await saveRecoveryCodes(page)
    const noEmailUser = await signedInUser(page, withoutEmail)
    await logout(page)
    expect(await login(page, withoutEmail, originalKey)).toEqual(noEmailUser)
    await logout(page)

    await harness.setEmailDelivery(true)
    await page.reload()
    await expectDelivery(page, true)
    const removeOriginalPasskey = await enablePasskey(page)
    await startRegistration(page, withEmail)
    await account(page).getByLabel('メールアドレス').fill(email)
    await button(page, '確認メールを送信').click()
    await expect(heading(page, '登録メールを確認')).toBeVisible()
    await fillSecret(account(page), 'メール確認値', await mailToken(harness))
    await button(page, 'メールを確認').click()
    await enrollPasskey(page, registerAuthenticator)
    const [emailCode] = await saveRecoveryCodes(page)
    const emailUser = await signedInUser(page, withEmail)
    await logout(page)
    const registrationMail = await harness.mailFiles()

    await harness.setEmailDelivery(false)
    await page.reload()
    await expectDelivery(page, false)
    const unavailable = await page.request.post(authUrl(page, 'recovery/start'), {
      headers: { Origin: harness.url, 'X-SousARC-CSRF': '1' },
      data: { id: withEmail, method: 'email_and_code' },
    })
    expect(unavailable.status()).toBe(503)
    expect(await unavailable.json()).toEqual({ error: 'unavailable' })
    await startCodeRecovery(page, withEmail, false)
    await expectInvalidProof(await verifyRecovery(page, emailCode))
    await expect(account(page).getByRole('alert')).toBeVisible()
    await expect(heading(page, '認証器の再登録')).toHaveCount(0)
    await button(page, 'ログインに戻る').click()
    expect(await login(page, withEmail)).toEqual(emailUser)
    await logout(page)
    expect(await harness.mailFiles()).toEqual(registrationMail)

    await harness.setEmailDelivery(true)
    await page.reload()
    await expectDelivery(page, true)
    await openRecovery(page, withEmail)
    const started = await submit(page, '復旧を開始', 'recovery/start')
    expect(started.status()).toBe(200)
    expect((await started.json()).next_step).toBe('recovery_email')
    await account(page).getByLabel('メールアドレス').fill(email)
    await button(page, '復旧メールを送信').click()
    await fillSecret(account(page), 'メール確認値', await mailToken(harness, registrationMail))
    // The same code rejected by the code-only flow can still be used with email.
    expect((await verifyRecovery(page, emailCode)).status()).toBe(200)
    await expect(heading(page, '認証器の再登録')).toBeVisible()
    await removeOriginalPasskey()
    await enablePasskey(page)
    await enrollPasskey(page, replaceAuthenticator)
    await saveRecoveryCodes(page)
    expect(await signedInUser(page, withEmail)).toEqual(emailUser)
    await logout(page)
    expect(await login(page, withEmail)).toEqual(emailUser)
    await logout(page)
    const deliveredMail = (await harness.mailFiles()).sort()
    expect(deliveredMail).toHaveLength(2)

    await startCodeRecovery(page, withoutEmail, true)
    expect((await verifyRecovery(page, noEmailCode)).status()).toBe(200)
    await expect(heading(page, '認証器の再登録')).toBeVisible()
    await enrollPasskey(page, replaceAuthenticator)
    await saveRecoveryCodes(page)
    expect(await signedInUser(page, withoutEmail)).toEqual(noEmailUser)
    await logout(page)
    expect(await login(page, withoutEmail)).toEqual(noEmailUser)
    expect((await harness.mailFiles()).sort()).toEqual(deliveredMail)
  } finally {
    await harness.close()
  }
})
