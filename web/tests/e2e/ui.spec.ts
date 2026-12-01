import { expect, test, type Locator, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { basename, join } from 'node:path'
import { startHarness } from './harness.ts'
import { account, button, downloadKeyFile, enablePasskey, enterKeySecrets, fillSecret, keyMethod, saveRecoveryCodes } from './auth-helpers.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
const owner = 'sprite-owner'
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

function entryButton(container: Locator, { title, id }: { title: string; id: string }) {
  return container.getByRole('button', { name: title }).filter({ hasText: id })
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
  const { keyPath, passphrase, pin } = await downloadKeyFile(page, '認証器を登録')
  const savedKey = form.getByLabel('保存した鍵ファイル', { exact: true })
  const finish = button(form, '認証器を登録')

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

  await saveRecoveryCodes(page)
  return { keyPath, passphrase, pin }
}

test('画面でパスキーを登録し、同じ認証器で再ログインする', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await enablePasskey(page)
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

test('閲覧タブの空画面、読み位置、検索と再読み込みを同じ利用者で復元する', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await page.setViewportSize({ width: 1100, height: 560 })
    await registerOwner(page, harness, 'value')
    const tree = await seedOwnerLibrary(page, harness)
    const main = page.getByRole('main')
    const tabs = page.getByRole('tablist', { name: '閲覧タブ' }).getByRole('tab')
    const add = button(page, '新しいタブを開く')
    const empty = page.getByText('左のナビゲーションから文書を選んでください。', { exact: true })
    const scrollTop = () => main.evaluate(pane => pane.scrollTop)

    await entryButton(tree, money).click()
    await expectDocument(main, money)
    await main.evaluate(pane => { pane.scrollTop = 90 })
    await expect.poll(scrollTop).toBe(90)
    await add.click()
    await expect(tabs.nth(1)).toHaveAccessibleName('新しいタブ')
    await expect(empty).toBeVisible()
    await page.reload()
    await expect(empty).toBeVisible()
    await expect(tabs.first()).toHaveAccessibleName(money.title)
    const opened = page.waitForEvent('popup')
    await page.evaluate(() => { window.open(location.href, '_blank') })
    const independent = await opened
    await expect(independent.getByRole('tab')).toHaveCount(1)
    await expect(independent.getByRole('tab')).toHaveAccessibleName(book.title)
    await independent.close()
    const search = page.getByRole('search')
    await search.getByLabel('検索範囲').selectOption('all')
    await search.getByRole('searchbox').fill('受け取る')
    await button(search, 'Search').click()
    const results = main.getByRole('region', { name: '検索結果', exact: true })
    await results.getByRole('button', { name: /^スプライトの通貨/ }).first().click()
    const article = await expectDocument(main, money)
    const heading = article.getByRole('heading', { level: 2, name: money.section, exact: true })
    await expect(heading).toBeInViewport()
    const hitTop = await scrollTop()
    expect(hitTop).toBeGreaterThan(100)
    await tabs.nth(1).press('Home')
    await expect(tabs.first()).toBeFocused()
    await expect.poll(scrollTop).toBe(90)
    await tabs.first().press('ArrowRight')
    await expect(tabs.nth(1)).toBeFocused()
    await expect.poll(scrollTop).toBe(hitTop)
    await main.evaluate(pane => { pane.scrollTop = 160 })
    await page.reload()
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true')
    await expect.poll(scrollTop).toBe(160)
    await button(main, '検索結果へ戻る').click()
    await expect(results.getByText(/受け取るもの/).first()).toBeVisible()
    const requested = page.waitForResponse(response => {
      const url = new URL(response.url())
      return url.pathname === '/api/v1/search' && url.searchParams.get('q') === '受け取る' && !url.searchParams.has('workshop')
    })
    await page.reload()
    expect((await requested).status()).toBe(200)
    await expect(results.getByText(/受け取るもの/).first()).toBeVisible()

    await add.click()
    await tabs.nth(2).press('ArrowLeft')
    await tabs.nth(1).press('Delete')
    await expect(tabs).toHaveCount(2)
    await expect(tabs.nth(1)).toBeFocused()
    await expect(empty).toBeVisible()
    await button(page, '新しいタブを閉じる').click()
    await expect(tabs).toHaveCount(1)
    await expect.poll(scrollTop).toBe(90)
    await page.route('**/api/v1/documents/*', route => route.fulfill({ status: 404 }), { times: 1 })
    await page.reload()
    await expect(empty).toBeVisible()
    await tabs.first().press('Delete')
    await expect(tabs).toHaveCount(1)
    await expect(tabs.first()).toBeFocused()
    await expect(empty).toBeVisible()
  } finally {
    await harness.close()
  }
})

test('本文とナビの幅、開閉、認証器追加の表示をデスクトップと狭い画面で保つ', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await page.setViewportSize({ width: 1440, height: 900 })
    await registerOwner(page, harness, 'value')
    const tree = await seedOwnerLibrary(page, harness)
    const nav = navigation(page)
    const main = page.getByRole('main')
    const footer = page.getByRole('contentinfo')
    const slider = page.getByRole('separator', { name: 'ナビゲーションと本文の境界' })
    const width = () => nav.evaluate(node => node.getBoundingClientRect().width)
    const top = () => main.evaluate(node => node.getBoundingClientRect().top)
    await expectDocument(main, book)
    const bookEntry = entryButton(tree, book)
    const bookCount = bookEntry.locator('.reader-entry-count')
    const cultureCount = entryButton(tree, culture).locator('.reader-entry-count')
    const description = '直下のPageは2件、Book自身と配下のPageを合わせて7件、Book Local Tagも含めて8件'
    await expect(bookCount).toHaveText('2/7(8)')
    await expect(bookCount).toHaveAttribute('title', description)
    await expect(bookEntry).toHaveAccessibleName(`${book.title} ${book.id}`)
    await expect(bookEntry).toHaveAccessibleDescription(description)
    await expect(cultureCount).toHaveText('3/4')
    await expect(entryButton(tree, money).locator('.reader-entry-count')).toHaveText('0/1')
    await expect(tree.locator('[data-kind="tag"] .reader-entry-count')).toHaveCount(0)
    await expect.poll(width).toBe(288)
    await page.screenshot({ path: info.outputPath('reader-1440.png') })
    await slider.press('ArrowRight')
    await expect.poll(width).toBe(296)
    const box = (await slider.boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + 60)
    await page.mouse.down()
    await page.mouse.move(box.x + box.width / 2 + 80, box.y + 60, { steps: 5 })
    await page.mouse.up()
    await expect.poll(width).toBe(376)
    await button(tree, 'スプライトの文化を折りたたむ').click()
    await expect(entryButton(tree, money)).toBeHidden()
    await expect(bookCount).toHaveText('2/7(8)')
    await expect(cultureCount).toHaveText('3/4')
    await button(footer, 'ナビゲーションを閉じる').click()
    await expect(nav).toBeHidden()
    await button(footer, 'ナビゲーションを開く').click()
    await expect.poll(width).toBe(376)
    await expect(button(tree, 'スプライトの文化を展開する')).toBeVisible()
    await slider.dblclick()
    await expect.poll(width).toBe(288)
    await slider.press('Home')
    await expect.poll(width).toBe(144)
    await expect(bookCount).toBeInViewport()
    const titleBox = (await bookEntry.locator('strong').boundingBox())!
    const countBox = (await bookCount.boundingBox())!
    expect(countBox.y).toBeGreaterThanOrEqual(titleBox.y + titleBox.height)
    expect(await tree.evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true)
    await slider.dblclick()
    await expect.poll(width).toBe(288)
    for (const viewport of [{ width: 768, height: 860 }, { width: 390, height: 844 }]) {
      await page.setViewportSize(viewport)
      await expect(nav).toBeHidden()
      await expect(main.getByRole('heading', { level: 1 })).toBeInViewport()
      await expect(main.locator('article p').first()).toBeInViewport()
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(viewport.width)
      await page.screenshot({ path: info.outputPath(`reader-${viewport.width}.png`) })
    }
    const table = main.getByRole('region', { name: 'スプライトの基本情報' })
    expect(await table.evaluate(node => {
      node.scrollLeft = 64
      return node.scrollLeft > 0 && node.offsetWidth <= document.documentElement.clientWidth
    })).toBe(true)
    const longTitle = '複数の資料を比較するための長い検索語'.repeat(3)
    await page.getByRole('searchbox').fill(longTitle)
    await button(page.getByRole('search'), 'Search').click()
    const longTab = page.getByRole('tab', { name: `検索「${longTitle}」` })
    await expect(longTab).toBeVisible()
    expect(await longTab.evaluate(node => node.scrollWidth > node.clientWidth)).toBe(true)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
    await button(page.getByRole('search'), 'Reset').click()
    await expectDocument(main, book)
    const bodyTop = await top()
    await button(page, '認証器を追加').click()
    const panel = page.getByRole('region', { name: '認証器の追加', exact: true })
    await panel.getByLabel(keyMethod, { exact: true }).check()
    await expect(panel.getByLabel('鍵ファイル', { exact: true })).toBeVisible()
    expect(await top()).toBe(bodyTop)
    await button(panel, '認証器の追加を中止').click()
    await button(page, '新しいタブを開く').click()
    await button(main, 'ナビゲーションを開く').click()
    await expect(main).toBeHidden()
    await expect(bookCount).toBeVisible()
    await entryButton(tree, life).click()
    await expect(nav).toBeHidden()
    await expectDocument(main, life)
  } finally {
    await harness.close()
  }
})
