import { expect, test, type Locator, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { randomInt, randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { basename, join } from 'node:path'
import { startHarness } from './harness.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
const owner = 'sprite-owner'
const keyMethod = '鍵ファイルと PIN（ML-DSA-87）'
const treeName = 'SousARCの文書ツリー'
const book = { title: 'スプライト設定', id: 'sprites-ideas', heading: 'スプライトの設定', section: '概要' }
const life = {
  title: 'スプライトの生態', id: 'sprites-life', heading: 'スプライトの生態', section: '住まいと食べ物',
  key: '01a1cdde-1b0b-7b0c-a925-b85f03a58d77',
}
const culture = {
  title: 'スプライトの文化', id: 'sprites-culture', heading: 'スプライトの文化', section: '季節の集い',
}
const money = {
  title: 'スプライトの通貨', id: 'sprites-money', heading: 'スプライトの通貨', section: '交換札の仕組み',
}
const documents = [
  book,
  life,
  { title: 'スプライトの子育て', id: 'sprites-childcare', heading: 'スプライトの子育て', section: '見守りの約束' },
  culture,
  { title: 'スプライトの教育', id: 'sprites-education', heading: 'スプライトの教育', section: '学びの段階' },
  { title: 'スプライトの技術', id: 'sprites-technology', heading: 'スプライトの技術', section: '素材と道具' },
  money,
]

// The account views and requests contain live, one-time test credentials.
test.use({ trace: 'off', screenshot: 'off', video: 'off' })

function button(container: Page | Locator, name: string) {
  return container.getByRole('button', { name, exact: true })
}

function entryButton(container: Locator, { title, id }: { title: string; id: string }) {
  return container.getByRole('button', { name: title }).filter({ hasText: id })
}

function account(page: Page) {
  return page.getByRole('region', { name: 'アカウント', exact: true })
}

function navigation(page: Page) {
  return page.getByRole('navigation', { name: '文書ナビゲーション' })
}

async function mailConfirmation(harness: Harness) {
  const files = async () => (await harness.mailFiles()).filter(name => name.endsWith('.eml'))
  await expect.poll(async () => (await files()).length, {
    message: '登録確認メールが SMTP 受信箱に届く', timeout: 15_000,
  }).toBe(1)
  const [filename] = await files()
  const mail = await readFile(join(harness.maildir, filename))
  const decoded = execFileSync('python3', ['-c', `
import email
import email.policy
import sys

message = email.message_from_binary_file(sys.stdin.buffer, policy=email.policy.default)
part = message.get_body(preferencelist=('plain',))
if part:
    print(part.get_content(), end='')
`], { input: mail, encoding: 'utf8', stdio: ['pipe', 'pipe', 'ignore'] })
  const match = /^(https:\/\/localhost:\d+\/#auth=email&flow_id=[A-Za-z0-9_-]{43}&email_token=([A-Za-z0-9_-]{43}))\r?\n\r?\n確認値\r?\n([A-Za-z0-9_-]{43})\s*$/m.exec(decoded)
  if (!match || !match[1].startsWith(`${harness.url}/#`) || match[2] !== match[3]) {
    throw new Error('登録メールのリンクまたは確認値を読み取れませんでした')
  }
  return { fragment: new URL(match[1]).hash, token: match[3] }
}

async function fillSecret(form: Locator, label: string, value: string) {
  const field = form.getByLabel(label, { exact: true })
  await expect(field).toBeEditable()
  // Locator.fill includes its value in action logs on failure.
  await field.evaluate((input: HTMLInputElement, secret) => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
    setter?.call(input, secret)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  }, value)
}

async function enterKeySecrets(form: Locator, passphrase: string, pin: string) {
  await fillSecret(form, 'ファイル用パスフレーズ', passphrase)
  await fillSecret(form, 'PIN（数字8〜12桁）', pin)
}

async function confirmRegistrationEmail(page: Page, harness: Harness, confirmation: 'link' | 'value') {
  await page.goto(harness.url)
  const form = account(page)
  await button(form, '新規登録').click()
  await form.getByLabel('利用者 ID').fill(owner)
  await form.getByLabel('表示名').fill('スプライト設定の所有者')
  await form.getByLabel('メールアドレス').fill(`${owner}@example.test`)
  await button(form, '確認メールを送信').click()
  await expect(form.getByRole('heading', { name: '登録メールを確認' })).toBeVisible()

  const { fragment, token } = await mailConfirmation(harness)
  if (confirmation === 'link') {
    // Follow the email link in the tab that initiated registration.
    await page.evaluate(hash => { location.hash = hash }, fragment)
  } else {
    await fillSecret(form, 'メール確認値', token)
    await button(form, 'メールを確認').click()
  }
  await expect(form.getByRole('heading', { name: '認証器の登録', exact: true })).toBeVisible()
  expect(await page.evaluate(() => location.hash === '')).toBe(true)
  return form
}

async function registerOwner(page: Page, harness: Harness, confirmation: 'link' | 'value') {
  const form = await confirmRegistrationEmail(page, harness, confirmation)
  const passphrase = randomUUID()
  const pin = String(randomInt(10_000_000, 100_000_000))
  await form.getByRole('radio', { name: keyMethod, exact: true }).check()
  await enterKeySecrets(form, passphrase, pin)
  await button(form, '鍵ファイルを作成').click()
  const saveKey = form.getByRole('link', { name: '鍵ファイルを保存', exact: true })
  const savedKey = form.getByLabel('保存した鍵ファイル', { exact: true })
  const finish = button(form, '認証器を登録')
  await expect(saveKey).toBeVisible()
  await expect(finish).toBeDisabled()
  const [download] = await Promise.all([page.waitForEvent('download'), saveKey.click()])
  const keyPath = await download.path()
  await expect(finish).toBeDisabled()

  const envelope = JSON.parse(await readFile(keyPath, 'utf8'))
  const firstCharacter = envelope.ciphertext[0] === 'A' ? 'B' : 'A'
  envelope.ciphertext = firstCharacter + envelope.ciphertext.slice(1)
  await savedKey.setInputFiles({
    name: basename(keyPath), mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(envelope)),
  })
  await expect(form.getByText('作成した鍵ファイルと一致しません。保存したファイルを選んでください。')).toBeVisible()
  await expect(finish).toBeDisabled()

  await savedKey.setInputFiles(keyPath)
  await expect(finish).toBeEnabled()
  await Promise.all([page.waitForEvent('filechooser'), savedKey.click()])
  // Playwright intercepts the picker, so simulate the browser's cancellation event.
  await savedKey.dispatchEvent('cancel', { bubbles: true })
  await expect(finish).toBeDisabled()

  await savedKey.setInputFiles(keyPath)
  await expect(finish).toBeEnabled()
  await finish.click()

  const recovery = page.getByRole('region', { name: '復旧コード', exact: true })
  await expect(recovery.getByRole('heading', { name: '復旧コード', exact: true })).toBeVisible({ timeout: 60_000 })
  const recoverySummary = await recovery.locator('code').evaluateAll(elements => {
    const values = elements.map(element => element.textContent ?? '')
    return { count: values.length, unique: new Set(values).size, valid: values.every(value => /^[A-Za-z0-9_-]{32}$/.test(value)) }
  })
  expect(recoverySummary).toEqual({ count: 8, unique: 8, valid: true })
  await button(recovery, '復旧コードを保存しました').click()
  await expect(recovery).toHaveCount(0)
  return { keyPath, passphrase, pin }
}

test('画面でパスキーを登録し、同じ認証器で再ログインする', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('WebAuthn.enable')
    await cdp.send('WebAuthn.addVirtualAuthenticator', { options: {
      protocol: 'ctap2', transport: 'usb', hasResidentKey: true, hasUserVerification: true,
      isUserVerified: true, automaticPresenceSimulation: true,
    } })
    const form = await confirmRegistrationEmail(page, harness, 'value')
    await form.getByRole('radio', { name: 'パスキー', exact: true }).check()
    await button(form, '認証器を登録').click()
    const recovery = page.getByRole('region', { name: '復旧コード', exact: true })
    await expect(recovery).toBeVisible({ timeout: 60_000 })
    await button(recovery, '復旧コードを保存しました').click()
    await button(page, 'ログアウト').click()
    await form.getByLabel('利用者 ID').fill(owner)
    await button(form, 'ログイン').click()
    await expect(navigation(page)).toBeVisible()
  } finally {
    await harness.close()
  }
})

async function seedOwnerLibrary(page: Page, harness: Harness) {
  await harness.seed(owner)
  await page.reload()
  const nav = navigation(page)
  await expect(nav.getByRole('combobox', { name: 'WorkShop', exact: true }).locator('option:checked')).toHaveText('SousARC')
  const tree = nav.getByRole('list', { name: treeName, exact: true })
  await expect(tree).toBeVisible()
  return tree
}

async function expectDocument(main: Locator, document: (typeof documents)[number]) {
  const article = main.getByRole('article', { name: document.title, exact: true })
  await expect(article).toHaveAttribute('aria-busy', 'false')
  await expect(article.getByRole('heading', { level: 1, name: document.heading, exact: true })).toBeVisible()
  await expect(article.getByRole('heading', { level: 2, name: document.section, exact: true })).toBeVisible()
  await expect(article.getByRole('alert')).toHaveCount(0)
  return article
}

test('画面で ML-DSA-87 を登録し、鍵ファイルでログインして文書と検索結果を閲覧する', async ({ page }, info) => {
  await page.setViewportSize({ width: 1080, height: 540 })
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    const { keyPath, passphrase, pin } = await registerOwner(page, harness, 'link')
    const controls = page.getByRole('region', { name: 'アカウント操作', exact: true })
    const otherTab = await page.context().newPage()
    await otherTab.goto(harness.url)
    await expect(navigation(otherTab)).toBeVisible()
    await button(controls, 'ログアウト').click()
    await expect(account(otherTab).getByRole('heading', { name: 'ログイン', exact: true })).toBeVisible()
    await expect(navigation(otherTab)).toHaveCount(0)
    await otherTab.close()
    const login = account(page)
    await expect(login.getByRole('heading', { name: 'ログイン', exact: true })).toBeVisible()
    await expect(navigation(page)).toHaveCount(0)
    await page.reload()

    await login.getByLabel('利用者 ID').fill(owner)
    await login.getByRole('radio', { name: keyMethod, exact: true }).check()
    await login.getByLabel('鍵ファイル', { exact: true }).setInputFiles({
      name: 'sousarc-key.json', mimeType: 'application/json', buffer: await readFile(keyPath),
    })
    await enterKeySecrets(login, passphrase, pin)
    await button(login, 'ログイン').click()
    await expect(controls).toBeVisible()

    const tree = await seedOwnerLibrary(page, harness)
    const main = page.getByRole('main')
    for (const document of documents) {
      const open = entryButton(tree, document)
      await open.click()
      await expect(open).toHaveAttribute('aria-current', 'page')
      await expectDocument(main, document)
    }

    const nav = navigation(page)
    await button(nav, 'Tags').click()
    const tags = nav.getByRole('list', { name: 'タグ一覧', exact: true })
    const tag = entryButton(tags, { title: 'スプライトの設定', id: 'sprites-setting' })
    await tag.click()
    await expect(tag).toHaveAttribute('aria-current', 'page')
    const related = main.getByRole('region', { name: '関連文書', exact: true })
    await entryButton(related, book).click()
    await expect(entryButton(tree, book)).toHaveAttribute('aria-current', 'page')
    await expectDocument(main, book)

    const search = page.getByRole('search')
    for (const [query, snippet] of [['交換札', '交換札の仕組み'], ['受け取る', '受け取るもの']]) {
      await search.getByRole('searchbox', { name: '検索語', exact: true }).fill(query)
      await button(search, 'Search').click()
      const results = main.getByRole('region', { name: '検索結果', exact: true })
      await expect(results).toHaveAttribute('aria-busy', 'false')
      await results.getByRole('button', { name: /^スプライトの通貨/ }).filter({ hasText: snippet }).click()

      const article = await expectDocument(main, money)
      const section = article.getByRole('heading', { level: 2, name: money.section, exact: true })
      await expect(section).toBeInViewport()
      expect(await section.evaluate(heading => heading.parentElement?.id)).toBe('_FbFaMe64-c')
      await expect.poll(() => section.evaluate(heading => {
        const pane = heading.closest('main')!
        return Math.abs(heading.getBoundingClientRect().top - pane.getBoundingClientRect().top)
      })).toBeLessThan(32)
    }
  } finally {
    await harness.close()
  }
})

test('閲覧画面は遅れて届いた本文を表示せず、壊れた SSDF の再試行で復帰する', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  const releaseStale = Promise.withResolvers<void>()
  try {
    await registerOwner(page, harness, 'value')
    const tree = await seedOwnerLibrary(page, harness)
    const main = page.getByRole('main')
    await expectDocument(main, book)
    let pageErrors = 0
    page.on('pageerror', () => { pageErrors++ })

    const lifeUrl = `${harness.url}/api/v1/documents/${life.key}`
    const staleReady = Promise.withResolvers<number>()
    const staleFinished = Promise.withResolvers<void>()
    await page.route(lifeUrl, async route => {
      const response = await route.fetch()
      staleReady.resolve(response.status())
      try {
        await releaseStale.promise
        await route.fulfill({ response })
      } finally {
        staleFinished.resolve()
      }
    }, { times: 1 })

    const previousRequest = page.waitForRequest(lifeUrl)
    await entryButton(tree, life).click()
    await expect(main.getByRole('status')).toHaveText('本文を読み込み中…')
    expect(await staleReady.promise).toBe(200)
    await entryButton(tree, culture).click()
    await expectDocument(main, culture)
    releaseStale.resolve()
    await staleFinished.promise
    const previousResponse = await (await previousRequest).response()
    if (previousResponse) await previousResponse.finished()
    await expectDocument(main, culture)
    await expect(main.getByRole('article', { name: life.title, exact: true })).toHaveCount(0)

    // A valid MessagePack map is still invalid SSDF without the document fields.
    await page.route(lifeUrl, route => route.fulfill({
      status: 200, contentType: 'application/msgpack', body: Buffer.from([0x80]),
    }), { times: 1 })
    await entryButton(tree, life).click()
    const failed = main.getByRole('article', { name: life.title, exact: true })
    await expect(failed.getByRole('alert')).toHaveText('本文を読み込めませんでした。')
    await expect(failed.getByRole('heading', { level: 2 })).toHaveCount(0)
    await expect(main.getByRole('article', { name: culture.title, exact: true })).toHaveCount(0)
    await button(failed, '再試行').click()
    await expectDocument(main, life)
    expect(pageErrors).toBe(0)
  } finally {
    releaseStale.resolve()
    await harness.close()
  }
})
