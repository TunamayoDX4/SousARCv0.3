import assert from 'node:assert/strict'
import { once } from 'node:events'
import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { createInterface } from 'node:readline'
import { readFile } from 'node:fs/promises'
import { after, before, test, type TestContext } from 'node:test'
import { chromium, expect, type Browser } from '@playwright/test'
import type { Entry } from './lab.ts'

let server: ChildProcess
let browser: Browser
let origin: string

before(async () => {
  const output = execFileSync('cargo', [
    'build', '--locked', '-p', 'sousarc-webauthn', '--example', 'preflight', '--message-format=json',
  ], { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 })
  const application = output.trim().split('\n').map(line => JSON.parse(line))
    .find(artifact => artifact.target?.name === 'preflight' && artifact.executable)
  assert.ok(application)
  const child = spawn(application.executable, [], {
    env: { ...process.env, SOUSARC_FIDO2_PORT: '0' }, stdio: ['ignore', 'pipe', 'inherit'],
  })
  server = child
  const ready = createInterface({ input: child.stdout })
  const address = await new Promise<string>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('検証サーバーが起動しません。')), 12000)
    child.once('error', reject)
    ready.once('close', () => { clearTimeout(timer); reject(new Error('検証サーバーが終了しました。')) })
    ready.on('line', line => {
      const match = line.match(/http:\/\/localhost:\d+\//)
      if (match) {
        clearTimeout(timer)
        resolve(match[0])
      }
    })
  })
  origin = address
  browser = await chromium.launch()
})

after(async () => {
  if (server && server.exitCode === null && server.signalCode === null && server.pid) {
    const stopped = once(server, 'exit')
    server.kill()
    await stopped
  }
  await browser?.close()
})

async function setup(t: TestContext, transport: 'usb' | 'nfc', auto = true) {
  const page = await browser.newPage()
  t.after(() => page.close())
  page.setDefaultTimeout(6000)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('WebAuthn.enable')
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', { options: {
    protocol: 'ctap2', transport, hasResidentKey: false, hasUserVerification: true,
    isUserVerified: true, automaticPresenceSimulation: auto,
  } })
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const register = button('キーを登録する')
  const login = button('ログインを試す')
  const report = async () => {
    const [download] = await Promise.all([page.waitForEvent('download'), button('JSON 保存').click()])
    const raw = await readFile(await download.path(), 'utf8')
    const { format, entries } = JSON.parse(raw) as { format: string; entries: Entry[] }
    assert.equal(format, 'sousarc-fido2-1')
    // Never echo a failed privacy check's input in the test reporter.
    const forbidden = /"((raw)?id|clientDataJSON|authenticatorData|signature|publicKey|userHandle|challenge(_id)?|attestationObject|pin|session|token|cookie)"\s*:/i
    assert.equal(forbidden.test(raw), false)
    assert.equal(/[a-zA-Z0-9_-]{40,}/.test(raw), false)
    return entries
  }
  return { page, cdp, authenticatorId, register, login, button, report }
}

for (const transport of ['usb', 'nfc'] as const) {
  test(transport + ' で登録、認証、再認証、ログの保存とリセットができる', async t => {
    const { page, register, login, button, report } = await setup(t, transport)
    if (transport === 'nfc') await page.setViewportSize({ width: 375, height: 812 })
    await page.goto(origin)
    await register.click()
    await login.click()
    await button('もう一度ログイン').click()
    await expect(page.getByText('検証成功。', { exact: false })).toBeVisible()
    const entries = await report()
    const read = entries.filter(e => e.phase === 'wasm')
    assert.equal(read.length, 3)
    assert.equal(read[0].data.transports, transport)
    assert.equal(read[0].data.algorithm, 'ES256')
    assert.equal(read[0].data.resident, 'no')
    assert.equal(read[0].data.attachment, 'cross-platform')
    for (const entry of read) {
      assert.equal(entry.data.UP, true)
      assert.equal(entry.data.UV, true)
      assert.equal(entry.data.rpMatch, true)
      assert.equal(entry.data.AT, entry.action === 'register')
    }
    assert.equal(entries.filter(e => e.phase === 'finish' && e.outcome === 'ok').length, 3)
    assert.equal(entries.filter(e => e.outcome === 'error').length, 0)
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true)
    await button('最初からやり直す').click()
    await expect(register).toBeEnabled()
    await expect(page.getByText('サーバーの検証データを削除しました')).toBeVisible()
  })
}

test('ログイン候補が配列でない場合、その内容を記録せず端末要求の前に止める', async t => {
  const { page, register, login, report } = await setup(t, 'usb')
  await page.goto(origin)
  await register.click()
  await expect(login).toBeEnabled()
  await page.route('**/lab/start', route => route.fulfill({ json: {
    method: 'webauthn', challenge_id: 'test',
    publicKey: { allowCredentials: { length: 'TEST_PRIVATE_DATA' } },
  } }))
  await login.click()
  await expect(login).toBeEnabled()
  const entries = await report()
  assert.equal(JSON.stringify(entries).includes('TEST_PRIVATE_DATA'), false)
  assert.equal(entries.at(-1)?.phase, 'start')
  assert.equal(entries.at(-1)?.data.reason, 'format')
})

test('キーを待つ間に中止すると完了要求を送らず、次の試行で登録できる', async t => {
  const { page, register, login, button, report, cdp, authenticatorId } = await setup(t, 'usb', false)
  let finished = 0
  page.on('request', request => { if (request.url().endsWith('/lab/finish')) finished++ })
  await page.goto(origin)
  await register.click()
  await expect(page.getByText('キーに登録を要求')).toBeVisible()
  await button('操作を中止').click()
  await expect(register).toBeEnabled()
  assert.equal(finished, 0)
  assert.equal((await report()).at(-1)?.outcome, 'cancelled')
  await cdp.send('WebAuthn.setAutomaticPresenceSimulation', { authenticatorId, enabled: true })
  await register.click()
  await expect(login).toBeEnabled()
  assert.equal(finished, 1)
})

test('ブラウザーの未加工エラーを記録せず、サーバーに拒否された場合も成功を表示しない', async t => {
  const { page, register, login, report } = await setup(t, 'usb')
  await page.addInitScript(() => {
    const original = navigator.credentials.create.bind(navigator.credentials)
    navigator.credentials.create = async () => {
      navigator.credentials.create = original
      throw new DOMException('TEST_PRIVATE_DATA', 'NotAllowedError')
    }
  })
  await page.goto(origin)
  await register.click()
  await expect(register).toBeEnabled()
  const denied = await report()
  assert.equal(denied.at(-1)?.data.reason, 'NotAllowedError')
  assert.ok(!JSON.stringify(denied).includes('TEST_PRIVATE_DATA'))
  await register.click()
  await expect(login).toBeEnabled()
  await page.route('**/lab/finish', route => route.fulfill({
    status: 422, json: { error: 'proof', detail: 'TEST_PRIVATE_DATA' },
  }))
  await login.click()
  await expect(login).toBeEnabled()
  const rejected = await report()
  assert.equal(rejected.at(-1)?.data.reason, 'proof')
  assert.equal(rejected.at(-1)?.outcome, 'error')
  assert.ok(!JSON.stringify(rejected).includes('TEST_PRIVATE_DATA'))
  await expect(page.getByText('検証成功。', { exact: false })).toHaveCount(0)
})
