import { expect, test, type Locator, type Page } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { basename, join } from 'node:path'
import { startHarness } from './harness.ts'
import { account, button, chooseAccountAction, userMenuButton, userOptions, downloadKeyFile, enablePasskey, enterKeySecrets, fillSecret, keyMethod, saveRecoveryCodes } from './auth-helpers.ts'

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
  const match = /^(https:\/\/localhost:\d+\/[\w./~-]*#auth=email&flow_id=[A-Za-z0-9_-]{43}&email_token=([A-Za-z0-9_-]{43}))\r?\n\r?\n確認値\r?\n([A-Za-z0-9_-]{43})\s*$/m.exec(decoded)
  if (!match || !match[1].startsWith(`${harness.base}/#`) || match[2] !== match[3]) {
    throw new Error('登録メールのリンクまたは確認値を読み取れませんでした')
  }
  return { fragment: new URL(match[1]).hash, token: match[3] }
}

async function confirmRegistrationEmail(page: Page, harness: Harness, confirmation: 'link' | 'value') {
  await page.goto(harness.base + '/')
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
  const { keyPath, passphrase, pin } = await downloadKeyFile(form, '認証器を登録')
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

for (const publicPath of [undefined, '/apps/arc/']) {
  test(`画面でパスキーを登録し、同じ認証器で再ログインする（${publicPath ?? '直下'}）`, async ({ page }, info) => {
    const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { publicPath })
    try {
      await enablePasskey(page)
      const form = await confirmRegistrationEmail(page, harness, publicPath ? 'link' : 'value')
      await form.getByRole('radio', { name: 'パスキー', exact: true }).check()
      await button(form, '認証器を登録').click()
      const recovery = page.getByRole('region', { name: '復旧コード', exact: true })
      await expect(recovery).toBeVisible({ timeout: 60_000 })
      await button(recovery, '復旧コードを保存しました').click()
      await chooseAccountAction(page, 'ログアウト')
      await form.getByLabel('利用者 ID').fill(owner)
      await button(form, 'ログイン').click()
      await expect(navigation(page)).toBeVisible()
    } finally {
      await harness.close()
    }
  })
}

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
    const otherTab = await page.context().newPage()
    await otherTab.goto(harness.url)
    await expect(navigation(otherTab)).toBeVisible()
    await chooseAccountAction(page, 'ログアウト')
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
    await expect(userMenuButton(page)).toBeVisible()

    const tree = await seedOwnerLibrary(page, harness)
    const main = page.getByRole('main')
    for (const document of documents) {
      const open = entryButton(tree, document)
      await open.dblclick()
      await expect(open).toHaveAttribute('aria-current', 'page')
      await expectDocument(main, document)
    }

    const nav = navigation(page)
    await button(nav, 'Tags').click()
    const tags = nav.getByRole('list', { name: 'タグ一覧', exact: true })
    const tag = entryButton(tags, { title: 'スプライトの設定', id: 'sprites-setting' })
    await tag.dblclick()
    await expect(tag).toHaveAttribute('aria-current', 'page')
    const related = main.getByRole('region', { name: '関連文書', exact: true })
    await related.getByRole('button', { name: `${book.title} ${book.id}`, exact: true }).click()
    await expect(entryButton(tree, book)).toHaveAttribute('aria-current', 'page')
    await expectDocument(main, book)

    const search = page.getByRole('search')
    for (const [query, field] of [['交換札', '見出し'], ['受け取る', '本文']]) {
      await search.getByRole('button', { name: /^詳細検索/ }).click()
      const settings = page.getByRole('dialog', { name: '詳細検索' })
      const fields = settings.getByRole('group', { name: '検索フィールド' })
      for (const name of ['タイトル', 'ID', '要約', '概要', '見出し', '本文']) {
        await fields.getByRole('checkbox', { name, exact: true }).setChecked(name === field)
      }
      await settings.getByRole('button', { name: '設定を閉じる' }).click()
      await search.getByRole('searchbox', { name: '検索語', exact: true }).fill(query)
      await button(search, 'Search').click()
      const results = main.getByRole('region', { name: '検索結果', exact: true })
      await expect(results).toHaveAttribute('aria-busy', 'false')
      await results.getByRole('button', { name: /^スプライトの通貨/ }).filter({ hasText: 'スプライトが取引に使う交換札の仕組みです。' }).click()

      const article = await expectDocument(main, money)
      const section = article.getByRole('heading', { level: 2, name: money.section, exact: true })
      await expect(section).toBeInViewport()
      expect(await section.evaluate(heading => heading.parentElement?.dataset.anchor)).toBe('_FbFaMe64-c')
      await expect.poll(() => section.evaluate(heading => {
        const pane = heading.closest('.reader-main')!
        return Math.abs(heading.getBoundingClientRect().top - pane.getBoundingClientRect().top)
      })).toBeLessThan(32)
    }
  } finally {
    await harness.close()
  }
})

test('文書ヘッダから親とタグを開き、コピーしたアドレスをログイン後に開ける', async ({ page }, info) => {
  await page.setViewportSize({ width: 1000, height: 560 })
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    const { keyPath, passphrase, pin } = await registerOwner(page, harness, 'value')
    const tree = await seedOwnerLibrary(page, harness)
    const header = page.getByRole('group', { name: '文書情報', exact: true })
    const address = header.getByRole('navigation', { name: '文書の階層 ID', exact: true })
    const scroller = page.locator('.reader-main')
    await expect(address).toHaveText(`${owner}/sousarc/${book.id}`)
    await expect(header.getByText('Book', { exact: true })).toBeVisible()
    await expect(scroller.getByText('小さな精霊、スプライトの暮らしと文化の設定です。')).toBeVisible()
    await expect(button(header, '子ページ作成')).toBeEnabled()
    await expect(button(header, '編集')).toBeEnabled()
    await expect(scroller).toHaveAttribute('data-position-ready', 'true')
    await expect.poll(() => scroller.evaluate(el => el.scrollHeight - el.clientHeight)).toBeGreaterThan(0)
    const headerTop = (await header.boundingBox())!.y
    await scroller.press('PageDown')
    await expect.poll(() => scroller.evaluate(element => element.scrollTop)).toBeGreaterThan(0)
    expect((await header.boundingBox())!.y).toBe(headerTop)
    await header.getByRole('list', { name: '付与タグ' }).getByRole('button', { name: /スプライトの設定/ }).click()
    await expect(header.getByText('Book Local Tag', { exact: true })).toBeVisible()
    await expect(page.getByText('本文はありません。', { exact: true })).toBeVisible()
    await expect(button(header, '編集')).toBeEnabled()
    await expect(button(header, '子ページ作成')).toHaveCount(0)
    await button(address, book.id).click()
    await expect(address).toHaveText(`${owner}/sousarc/${book.id}`)

    const child = documents[2]
    await entryButton(tree, child).dblclick()
    const path = `${owner}/sousarc/${book.id}/${life.id}/${child.id}`
    await expect(address).toHaveText(path)
    await expect(header.getByRole('list', { name: '付与タグ' })).toHaveCount(0)
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: harness.url })
    await button(header, 'アドレスをコピー').click()
    await expect(header.getByRole('status')).toHaveText('コピーしました')
    const copied = await page.evaluate(() => navigator.clipboard.readText())
    const link = new URL(copied)
    expect(link.origin).toBe(harness.url)
    expect(link.searchParams.get('read')).toBe(path)

    await chooseAccountAction(page, 'ログアウト')
    const login = account(page)
    // Navigating immediately can cancel the asynchronous logout request.
    await expect(login.getByLabel('利用者 ID')).toBeVisible()
    await page.goto(copied)
    await login.getByLabel('利用者 ID').fill(owner)
    await login.getByRole('radio', { name: keyMethod, exact: true }).check()
    await login.getByLabel('鍵ファイル', { exact: true }).setInputFiles(keyPath)
    await enterKeySecrets(login, passphrase, pin)
    await button(login, 'ログイン').click()
    await expectDocument(page.getByRole('main'), child)
    await expect(page).toHaveURL(copied)

    await page.setViewportSize({ width: 390, height: 560 })
    await page.route(url => url.pathname === '/api/v1/document-header' && url.searchParams.get('path') === path,
      route => route.fulfill({ status: 503 }), { times: 1 })
    await page.reload()
    await expect(page.getByRole('alert')).toHaveText('文書のアドレスを確認できませんでした。')
    await button(page, '再試行').click()
    await expect(address).toHaveText(path)
    await expect(page.getByRole('tab')).toHaveCount(1)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
    await page.evaluate(() => {
      Object.defineProperty(navigator.clipboard, 'writeText', {
        value: () => Promise.reject(new Error('clipboard unavailable')),
      })
    })
    await button(header, 'アドレスをコピー').click()
    const manualCopy = header.getByRole('textbox', { name: 'コピー用の文書 URL' })
    await expect(manualCopy).toHaveValue(copied)
    await expect(manualCopy).toBeFocused()
    expect(await manualCopy.evaluate((element: HTMLInputElement) =>
      element.selectionStart === 0 && element.selectionEnd === element.value.length)).toBe(true)
    await button(address, life.id).click()
    await expectDocument(page.getByRole('main'), life)
    await expect(page).toHaveURL(`${harness.url}/`)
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
    await entryButton(tree, life).dblclick()
    await expect(main.getByRole('status').filter({ hasText: /^本文を読み込み中…$/ })).toBeVisible()
    expect(await staleReady.promise).toBe(200)
    await entryButton(tree, culture).dblclick()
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
    await entryButton(tree, life).dblclick()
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
  const releaseFooter = Promise.withResolvers<void>()
  try {
    await page.setViewportSize({ width: 1100, height: 560 })
    await registerOwner(page, harness, 'value')
    const tree = await seedOwnerLibrary(page, harness)
    const main = page.getByRole('main')
    const tabs = page.getByRole('tablist', { name: '閲覧タブ' }).getByRole('tab')
    const add = button(page, '新しいタブを開く')
    const empty = page.getByText('左のナビゲーションから文書を選んでください。', { exact: true })
    const scroller = main.locator('.reader-main')
    const scrollTop = () => scroller.evaluate(pane => pane.scrollTop)

    await page.route('**/api/v1/documents/*/collection', async route => {
      await releaseFooter.promise
      await route.continue()
    }, { times: 1 })
    await entryButton(tree, money).dblclick()
    await expectDocument(main, money)
    await scroller.evaluate(pane => { pane.scrollTop = 90 })
    await expect.poll(scrollTop).toBe(90)
    await add.click()
    releaseFooter.resolve()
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
    await search.getByRole('button', { name: /^詳細検索/ }).click()
    const settings = page.getByRole('dialog', { name: '詳細検索' })
    await settings.getByRole('radio', { name: '全WorkShop' }).check()
    await settings.getByRole('button', { name: '設定を閉じる' }).click()
    await search.getByRole('searchbox').fill('受け取る')
    await button(search, 'Search').click()
    const results = main.getByRole('region', { name: '検索結果', exact: true })
    await results.getByRole('button', { name: /^スプライトの通貨/ }).first().click()
    const article = await expectDocument(main, money)
    const heading = article.getByRole('heading', { level: 2, name: money.section, exact: true })
    await expect.poll(scrollTop).toBeGreaterThan(100)
    await expect(heading).toBeInViewport()
    const hitTop = await scrollTop()
    await tabs.nth(1).press('Home')
    await expect(tabs.first()).toBeFocused()
    await expect.poll(scrollTop).toBe(90)
    await tabs.first().press('ArrowRight')
    await expect(tabs.nth(1)).toBeFocused()
    await expect.poll(scrollTop).toBe(hitTop)
    await scroller.evaluate(pane => { pane.scrollTop = 160 })
    await page.reload()
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true')
    await expect.poll(scrollTop).toBe(160)
    await button(main, '検索結果へ戻る').click()
    await expect(results.getByText(/スプライトが取引に使う交換札の仕組みです。/).first()).toBeVisible()
    const requested = page.waitForResponse(response => {
      const url = new URL(response.url())
      const request = response.request()
      if (url.pathname !== '/api/v1/search' || request.method() !== 'QUERY') return false
      const body = request.postDataJSON()
      return body.query === '受け取る' && body.workshop == null && body.book == null
    })
    await page.reload()
    expect((await requested).status()).toBe(200)
    await expect(results.getByText(/スプライトが取引に使う交換札の仕組みです。/).first()).toBeVisible()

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
    releaseFooter.resolve()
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
    await expect(bookEntry).toHaveAccessibleDescription(new RegExp(`^${description} .*Spaceで選択.*Enterを押すと開きます。$`))
    await expect(cultureCount).toHaveText('3/4')
    await expect(entryButton(tree, money).locator('.reader-entry-count')).toHaveText('0/1')
    await expect(tree.locator('[data-kind="tag"] .reader-entry-count')).toHaveCount(0)
    await expect.poll(width).toBe(288)
    await page.screenshot({ path: info.outputPath('reader-1440.png') })
    const trigger = userMenuButton(page)
    const menu = page.getByRole('menu', { name: 'ユーザメニュー' })
    await expect(trigger).toHaveAccessibleName('スプライト設定の所有者')
    await expect(menu).toBeHidden()
    await trigger.press('Enter')
    const menuBox = (await menu.boundingBox())!
    const triggerBox = (await trigger.boundingBox())!
    expect(menuBox.y).toBeCloseTo(triggerBox.y + triggerBox.height, 0)
    expect(Math.abs(menuBox.x + menuBox.width - triggerBox.x - triggerBox.width)).toBeLessThan(3)
    await page.getByRole('searchbox').click()
    await expect(menu).toBeHidden()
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
      if (!(node instanceof HTMLElement)) return false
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
    await trigger.click()
    await trigger.click()
    await expect(menu).toBeHidden()
    await trigger.press('Space')
    await expect(menu.getByRole('menuitem')).toHaveText(['オプション', '認証方法の追加', '画像管理', 'ログアウト'])
    await expect(menu.getByRole('menuitem', { name: 'オプション', exact: true })).toBeFocused()
    await page.keyboard.press('ArrowDown')
    await expect(menu.getByRole('menuitem', { name: '認証方法の追加' })).toBeFocused()
    await page.keyboard.press('ArrowDown')
    await expect(menu.getByRole('menuitem', { name: '画像管理' })).toBeFocused()
    await page.keyboard.press('ArrowDown')
    await expect(menu.getByRole('menuitem', { name: 'ログアウト' })).toBeFocused()
    await expect(menu).toBeInViewport({ ratio: 1 })
    await page.keyboard.press('Escape')
    await expect(trigger).toBeFocused()
    await chooseAccountAction(page, '認証方法の追加')
    const panel = userOptions(page)
    await expect(panel.getByRole('heading', { name: 'ログイン認証方式' })).toBeFocused()
    await panel.getByLabel(keyMethod, { exact: true }).check()
    await expect(panel.getByLabel('鍵ファイル', { exact: true })).toBeVisible()
    expect(await top()).toBe(bodyTop)
    await button(panel, '閉じる').click()
    await expect(trigger).toBeFocused()
    await button(page, '新しいタブを開く').click()
    await button(main, 'ナビゲーションを開く').click()
    await expect(main).toBeHidden()
    await expect(bookCount).toBeVisible()
    await entryButton(tree, life).dblclick()
    await expect(nav).toBeHidden()
    await expectDocument(main, life)
  } finally {
    await harness.close()
  }
})

type Point = { x: number; y: number }
type PaneEdge = 'left' | 'right' | 'top' | 'bottom' | 'center'

function readerTab(page: Page, id: number) {
  return page.locator(`#reader-tab-${id}`)
}

function paneForTab(page: Page, id: number) {
  return page.locator('[data-reader-pane]').filter({ has: readerTab(page, id) })
}

async function box(locator: Locator) {
  const rect = await locator.boundingBox()
  if (!rect) throw new Error('操作対象の領域が表示されていません')
  return rect
}

async function pointAt(locator: Locator, edge: PaneEdge = 'center'): Promise<Point> {
  const rect = await box(locator)
  return {
    x: rect.x + (edge === 'left' ? 2 : edge === 'right' ? rect.width - 2 : rect.width / 2),
    y: rect.y + (edge === 'top' ? 2 : edge === 'bottom' ? rect.height - 2 : rect.height / 2),
  }
}

async function beginDrag(page: Page, from: Locator, to: Point) {
  const start = await pointAt(from)
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps: 8 })
}

async function drag(page: Page, from: Locator, to: Point) {
  await beginDrag(page, from, to)
  await page.mouse.up()
}

async function dropOnPane(page: Page, source: number, destination: number, edge: PaneEdge) {
  const scroller = paneForTab(page, destination).locator('.reader-main')
  await drag(page, readerTab(page, source), await pointAt(scroller, edge))
}

async function tabOrder(pane: Locator) {
  return pane.getByRole('tab').evaluateAll(tabs => tabs.map(tab => Number(tab.id.replace('reader-tab-', ''))))
}

test('前後挿入、他ペインとの合流、マウスとタッチのドラッグ中断', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await registerOwner(page, harness, 'value')
    const main = page.getByRole('main')
    const group = paneForTab(page, 1)
    await expect(readerTab(page, 1)).toBeVisible()
    await dropOnPane(page, 1, 1, 'right')
    await expect(main.getByRole('tabpanel')).toHaveCount(1)
    await button(group, '新しいタブを開く').click()
    await button(group, '新しいタブを開く').click()
    await drag(page, readerTab(page, 3), await pointAt(readerTab(page, 1), 'left'))
    await expect.poll(() => tabOrder(group)).toEqual([3, 1, 2])
    await drag(page, readerTab(page, 3), await pointAt(readerTab(page, 2), 'right'))
    await expect.poll(() => tabOrder(group)).toEqual([1, 2, 3])
    await readerTab(page, 3).press('Alt+ArrowLeft')
    await expect.poll(() => tabOrder(group)).toEqual([1, 3, 2])

    const right = await pointAt(group.locator('.reader-main'), 'right')
    await beginDrag(page, readerTab(page, 3), right)
    await expect(main.locator('[data-reader-drop="right"]')).toBeVisible()
    await page.keyboard.press('Escape')
    await page.mouse.up()
    await expect(main.locator('[data-reader-drop]')).toHaveCount(0)
    await expect(main.getByRole('tabpanel')).toHaveCount(1)

    const touch = await page.context().newCDPSession(page)
    try {
      await touch.send('Emulation.setTouchEmulationEnabled', { enabled: true })
      const start = await pointAt(readerTab(page, 3))
      await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [start] })
      await touch.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [right] })
      await expect(main.locator('[data-reader-drop="right"]')).toBeVisible()
      await touch.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] })
      await expect(main.locator('[data-reader-drop]')).toHaveCount(0)
      await expect(main.getByRole('tabpanel')).toHaveCount(1)
      await expect.poll(() => tabOrder(group)).toEqual([1, 3, 2])
    } finally {
      await touch.send('Emulation.setTouchEmulationEnabled', { enabled: false })
      await touch.detach()
    }
    await dropOnPane(page, 3, 1, 'right')
    await expect(main.getByRole('tabpanel')).toHaveCount(2)
    await dropOnPane(page, 3, 1, 'center')
    await expect(main.getByRole('tabpanel')).toHaveCount(1)
    await expect.poll(() => tabOrder(group)).toEqual([1, 2, 3])
    await expect(readerTab(page, 3)).toBeFocused()
  } finally {
    await harness.close()
  }
})

test('四辺で5つのペインを作り、各境界の寸法と均等化を実際の表示で確認する', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await page.setViewportSize({ width: 1920, height: 1200 })
    await registerOwner(page, harness, 'value')
    await seedOwnerLibrary(page, harness)
    const left = paneForTab(page, 1)
    const right = paneForTab(page, 2)
    const top = paneForTab(page, 3)
    const main = page.getByRole('main')
    const columns = main.locator('[role="separator"][aria-orientation="vertical"]')
    const rows = main.locator('[role="separator"][aria-orientation="horizontal"]')
    await expectDocument(left, book)
    await button(left, '新しいタブを開く').click()
    await dropOnPane(page, 2, 1, 'right')
    await expect(columns).toHaveCount(1)
    expect((await box(right)).x).toBeGreaterThan((await box(left)).x)
    const center = await pointAt(columns)
    await drag(page, columns, { x: 1, y: center.y })
    const available = await left.locator('.reader-main').evaluate(el => {
      const style = getComputedStyle(el)
      const width = el.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
      const measure = document.createElement('span')
      measure.style.cssText = 'display:block;width:12ic'
      el.append(measure)
      const minimum = measure.getBoundingClientRect().width
      measure.remove()
      return { width, minimum }
    })
    expect(available.width).toBeGreaterThanOrEqual(available.minimum - 1)
    expect(available.width).toBeLessThan(available.minimum + 32)
    // The active left pane cannot be split again on its width at this size.
    await button(left, '新しいタブを開く').click()
    await beginDrag(page, readerTab(page, 3), await pointAt(left.locator('.reader-main'), 'left'))
    await expect(main.locator('[data-drop-denied]')).toBeVisible()
    await page.mouse.up()
    await expect(main.getByRole('tabpanel')).toHaveCount(2)

    await columns.dblclick()
    await expect.poll(async () => Math.abs((await box(left)).width - (await box(right)).width)).toBeLessThan(2)
    const leftBox = await box(left)
    await dropOnPane(page, 3, 2, 'top')
    await expect(rows).toHaveCount(1)
    expect((await box(top)).y).toBeLessThan((await box(right)).y)
    const row = await pointAt(rows)
    await drag(page, rows, { x: row.x, y: 1 })
    const availableHeight = await top.locator('.reader-main').evaluate(el => {
      const style = getComputedStyle(el)
      return el.clientHeight - parseFloat(style.paddingBlockStart) - parseFloat(style.paddingBlockEnd)
    })
    const minHeight = await left.locator('.reader-content').evaluate(el => 3 * parseFloat(getComputedStyle(el).lineHeight))
    expect(availableHeight).toBeGreaterThanOrEqual(minHeight - 1)
    expect(availableHeight).toBeLessThan(minHeight + 32)
    await rows.dblclick()
    await expect.poll(async () => Math.abs((await box(top)).height - (await box(right)).height)).toBeLessThan(2)
    expect(await box(left)).toEqual(leftBox)
    await button(top, '新しいタブを開く').click()
    await dropOnPane(page, 4, 1, 'bottom')
    const bottom = paneForTab(page, 4)
    expect((await box(bottom)).y).toBeGreaterThan((await box(left)).y)
    await button(bottom, '新しいタブを開く').click()
    await dropOnPane(page, 5, 3, 'left')
    await expect(main.getByRole('tabpanel')).toHaveCount(5)
    expect((await box(paneForTab(page, 5))).x).toBeLessThan((await box(top)).x)
    await expect(rows).toHaveCount(2)
    await expect(columns).toHaveCount(2)
    const original = await box(bottom)
    const switcher = page.getByRole('combobox', { name: '表示ペイン' })
    // デスクトップ幅でも、左ナビの開閉によって本文領域の分割可否は変わる。
    await page.setViewportSize({ width: 1000, height: 1200 })
    await expect(navigation(page)).toBeVisible()
    await expect(switcher).toBeVisible()
    await button(page.getByRole('contentinfo'), 'ナビゲーションを閉じる').click()
    await expect(main.getByRole('tabpanel')).toHaveCount(5)
    await button(page.getByRole('contentinfo'), 'ナビゲーションを開く').click()
    await expect(switcher).toBeVisible()
    await page.setViewportSize({ width: 390, height: 844 })
    await expect(switcher).toBeVisible()
    await expect(switcher.locator('option')).toHaveCount(5)
    await expect(main.getByRole('tabpanel')).toHaveCount(1)
    await switcher.selectOption({ index: 0 })
    await expect(left).toBeVisible()
    await page.setViewportSize({ width: 1920, height: 1200 })
    await expect(main.getByRole('tabpanel')).toHaveCount(5)
    await expect.poll(() => box(bottom)).toEqual(original)
  } finally {
    await harness.close()
  }
})

test('同一文書を二つの読み位置で復元し、前面ペインだけで検索ヒットへ移る', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0])
  try {
    await page.setViewportSize({ width: 1440, height: 560 })
    await registerOwner(page, harness, 'value')
    const tree = await seedOwnerLibrary(page, harness)
    const first = paneForTab(page, 1)
    const second = paneForTab(page, 2)
    await entryButton(tree, money).dblclick()
    await expectDocument(first, money)
    await button(first, '新しいタブを開く').click()
    await entryButton(tree, money).dblclick()
    await expectDocument(second, money)
    await dropOnPane(page, 2, 1, 'right')
    await expect(page.getByRole('tabpanel')).toHaveCount(2)
    await expectDocument(first, money)
    await expectDocument(second, money)
    const left = first.locator('.reader-main')
    const right = second.locator('.reader-main')
    const divider = page.getByRole('main').getByRole('separator')
    const origin = await pointAt(divider)
    await drag(page, divider, { x: origin.x - 64, y: origin.y })
    const leftWidth = (await box(first)).width
    expect(leftWidth).toBeLessThan((await box(second)).width - 100)
    await left.evaluate(el => { el.scrollTop = 72 })
    await right.evaluate(el => { el.scrollTop = 156 })
    await page.reload()
    await expect.poll(() => left.evaluate(el => el.scrollTop)).toBe(72)
    await expect.poll(() => right.evaluate(el => el.scrollTop)).toBe(156)
    await expect.poll(async () => (await box(first)).width).toBe(leftWidth)
    await first.getByRole('tabpanel').focus()
    await expect(first).toHaveAttribute('data-foreground', 'true')
    const search = page.getByRole('search')
    await search.getByRole('searchbox').fill('受け取る')
    await button(search, 'Search').click()
    const result = first.getByRole('region', { name: '検索結果' })
    await result.getByRole('button', { name: /^スプライトの通貨/ }).first().click()
    await expectDocument(first, money)
    await expect(first.getByRole('heading', { level: 2, name: money.section })).toBeInViewport()
    const anchor = '[data-anchor="_FbFaMe64-c"]'
    expect(await first.locator(anchor).getAttribute('id')).not.toBe(await second.locator(anchor).getAttribute('id'))
    expect(await right.evaluate(el => el.scrollTop)).toBe(156)
    await expect.poll(() => left.evaluate(el => el.scrollTop)).toBeGreaterThan(72)
  } finally {
    await harness.close()
  }
})
