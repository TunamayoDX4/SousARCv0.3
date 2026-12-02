import { expect, type Locator, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { randomInt, randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import type { startHarness } from './harness.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
export const keyMethod = '鍵ファイルと PIN（ML-DSA-87）'
export const account = (page: Page) => page.getByRole('region', { name: 'アカウント', exact: true })
export const heading = (page: Page, name: string) => page.getByRole('heading', { name, exact: true })
export const button = (container: Page | Locator, name: string) => container.getByRole('button', { name, exact: true })
export const recoveryCodes = (page: Page) => page.getByRole('region', { name: '復旧コード', exact: true })

export const userMenuButton = (page: Page) => page.getByRole('region', { name: 'アカウント操作', exact: true })
  .locator('button[aria-haspopup="menu"]')
export const userOptions = (page: Page) => page.getByRole('dialog', { name: 'ユーザオプション', exact: true })

export async function chooseAccountAction(page: Page, name: string) {
  await userMenuButton(page).click()
  await page.getByRole('menu', { name: 'ユーザメニュー', exact: true }).getByRole('menuitem', { name, exact: true }).click()
}

export async function enablePasskey(page: Page) {
  const session = await page.context().newCDPSession(page)
  await session.send('WebAuthn.enable')
  const { authenticatorId } = await session.send('WebAuthn.addVirtualAuthenticator', { options: {
    protocol: 'ctap2', transport: 'usb', hasResidentKey: true, hasUserVerification: true,
    isUserVerified: true, automaticPresenceSimulation: true,
  } })
  return () => session.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId })
}

export async function mailToken(harness: Harness, previous: string[] = []) {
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

export async function fillSecret(form: Locator, label: string, value: string) {
  const field = form.getByLabel(label, { exact: true })
  await expect(field).toBeEditable()
  // Locator.fill includes its value in action logs on failure.
  await field.evaluate((input: HTMLInputElement, secret) => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
    set?.call(input, secret)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  }, value)
}

export async function enterKeySecrets(form: Locator, passphrase: string, pin: string) {
  await fillSecret(form, 'ファイル用パスフレーズ', passphrase)
  await fillSecret(form, 'PIN（数字8〜12桁）', pin)
}

export async function downloadKeyFile(form: Locator, submitLabel: string) {
  const passphrase = randomUUID()
  const pin = String(randomInt(10_000_000, 100_000_000))
  await form.getByRole('radio', { name: keyMethod, exact: true }).check()
  await enterKeySecrets(form, passphrase, pin)
  await button(form, '鍵ファイルを作成').click()
  const saveKey = form.getByRole('link', { name: '鍵ファイルを保存', exact: true })
  const finish = button(form, submitLabel)
  await expect(saveKey).toBeVisible()
  await expect(finish).toBeDisabled()
  const [download] = await Promise.all([form.page().waitForEvent('download'), saveKey.click()])
  const keyPath = await download.path()
  await expect(finish).toBeDisabled()
  return { keyPath, passphrase, pin }
}

export async function saveRecoveryCodes(page: Page) {
  const recovery = recoveryCodes(page)
  await expect(recovery.getByRole('heading', { name: '復旧コード', exact: true })).toBeVisible({ timeout: 60_000 })
  const codes = await recovery.locator('code').allTextContents()
  expect({
    count: codes.length,
    unique: new Set(codes).size,
    valid: codes.every(code => /^[A-Za-z0-9_-]{32}$/.test(code)),
  }).toEqual({ count: 8, unique: 8, valid: true })
  await button(recovery, '復旧コードを保存しました').click()
  await expect(recovery).toHaveCount(0)
  return codes
}
