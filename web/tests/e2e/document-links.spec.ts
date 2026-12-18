import { expect, test, type Locator, type Page } from '@playwright/test'
import { randomBytes, randomUUID } from 'node:crypto'
import { rm } from 'node:fs/promises'
import type { BlockNode, EditableBody, Entry, InlineNode, SaveReceipt } from '../../src/reader/types.ts'
import {
  account, button, chooseAccountAction, downloadKeyFile, enterKeySecrets, heading, keyMethod,
  saveRecoveryCodes, userMenuButton,
} from './auth-helpers.ts'
import {
  article, book, confirmPage, edit, editPath, entry, form, header, openChildPageDialog,
  pageId, pageTitle, postDocument, readerTabList, snapshot, tree, wire,
} from './editor-library.ts'
import { startHarness } from './harness.ts'

// Registration displays live credentials. Keep recording disabled throughout the scenario.
test.use({ trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1440, height: 800 } })

const owner = 'links-qa'
const source = { title: '参照をまとめるページ', id: 'links-source' }
const destination = { title: '参照されるページ', id: 'links-target' }
const targetHeading = '参照先の見出し'
const draftHeading = '新しく追加した見出し'
const copyHeadingLabel = '見出しへのリンクをコピー'
const japaneseLine = 'あいうえおかきくけこさしすせそ'
const selectedJapanese = 'かきくけこ'
const external = 'https://example.org/links/reference'
const key = () => randomBytes(8).toString('base64url')
const text = (value: string): InlineNode<true> => ({ type: 'text', key: key(), text: value })
const paragraph = (value = ''): BlockNode<true> => ({
  type: 'paragraph', key: key(), children: value ? [text(value)] : [],
})
const row = (page: Page, title: string) => entry(tree(page), title)
const activeTab = (page: Page) => readerTabList(page).getByRole('tab', { selected: true })
const bodyEditor = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
const menuItem = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true })
const readClipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText())
const writeClipboard = (page: Page, value: string) => page.evaluate(value => navigator.clipboard.writeText(value), value)
const selection = (page: Page) => page.evaluate(() => getSelection()?.toString())

async function registerAndLogIn(page: Page, origin: string) {
  await page.goto(origin)
  const auth = account(page)
  await button(auth, '新規登録').click()
  await auth.getByLabel('利用者 ID').fill(owner)
  await auth.getByLabel('表示名').fill(owner)
  await expect(auth.getByLabel('メールアドレス', { exact: true })).toHaveCount(0)
  await button(auth, '認証器の登録へ').click()
  await expect(heading(page, '認証器の登録')).toBeVisible()
  const { keyPath, passphrase, pin } = await downloadKeyFile(auth, '認証器を登録')
  try {
    await auth.getByLabel('保存した鍵ファイル', { exact: true }).setInputFiles(keyPath)
    await expect(button(auth, '認証器を登録')).toBeEnabled()
    await button(auth, '認証器を登録').click()
    await saveRecoveryCodes(page)
    await expect(userMenuButton(page)).toHaveAccessibleName(owner)

    await chooseAccountAction(page, 'ログアウト')
    await expect(heading(page, 'ログイン')).toBeVisible()
    const me = origin + '/api/v1/auth/me'
    expect((await page.request.get(me)).status()).toBe(401)

    await auth.getByLabel('利用者 ID').fill(owner)
    await auth.getByRole('radio', { name: keyMethod, exact: true }).check()
    await auth.getByLabel('鍵ファイル', { exact: true }).setInputFiles(keyPath)
    await enterKeySecrets(auth, passphrase, pin)
    await button(auth, 'ログイン').click()
    await expect(userMenuButton(page)).toHaveAccessibleName(owner, { timeout: 60_000 })
    expect((await page.request.get(me)).status()).toBe(200)
  } finally {
    await rm(keyPath, { force: true })
  }
}

async function createPage(page: Page, doc: { title: string; id: string }): Promise<Entry> {
  await row(page, book.title).dblclick()
  await expect(article(page, book.title)).toHaveAttribute('aria-busy', 'false')
  const dialog = await openChildPageDialog(page)
  await pageTitle(dialog).fill(doc.title)
  await pageId(dialog).fill(doc.id)
  const { entry } = await confirmPage(page, doc.title)
  await view(page, doc.title)
  return entry
}

async function replaceStoredBody(page: Page, entry: Entry, children: BlockNode<true>[]) {
  const original = await snapshot(page, entry.key)
  const body: EditableBody = {
    schema_version: 9,
    'doc-root': { type: 'section', anchor: key(), heading: { level: 1, title: entry.title }, children },
  }
  expect(await postDocument(page, editPath(entry.key), 'update', {
    base_revision: original.revision, request_id: randomUUID(), body,
  })).toBe(200)
}

async function view(page: Page, title: string) {
  await button(form(page), '閲覧に戻る').click()
  await expect(article(page, title)).toHaveAttribute('aria-busy', 'false')
}

async function save(page: Page, entry: Entry) {
  const [response] = await Promise.all([
    page.waitForResponse(response => new URL(response.url()).pathname === editPath(entry.key)
      && response.request().method() === 'POST'),
    button(form(page), '保存').click(),
  ])
  expect(response.status()).toBe(200)
  const { revision } = (await wire()).decode('saveReceipt', await response.body()) as SaveReceipt
  await expect(form(page).locator('footer').getByRole('status')).toContainText('作業版 ' + revision)
}

async function copyHeading(page: Page, target: Locator, expectedUrl: string) {
  await writeClipboard(page, 'コピー前')
  await target.click({ button: 'right' })
  await menuItem(page, copyHeadingLabel).click()
  await expect.poll(() => readClipboard(page)).toBe(expectedUrl)
  return readClipboard(page)
}

async function currentTab(page: Page) {
  const id = await activeTab(page).getAttribute('id')
  if (!id) throw new Error('現在のタブがありません。')
  return readerTabList(page).locator(`[id="${id}"]`)
}

async function dragText(page: Page, block: Locator, from: number, to: number) {
  await block.scrollIntoViewIfNeeded()
  const points = await block.evaluate((p, offsets) => {
    const node = document.createTreeWalker(p, NodeFilter.SHOW_TEXT).nextNode()
    if (!node) throw new Error('選択する文字列がありません。')
    return offsets.map(offset => {
      const range = document.createRange()
      range.setStart(node, offset)
      range.collapse(true)
      const rect = range.getBoundingClientRect()
      return { x: rect.x, y: rect.y + rect.height / 2 }
    })
  }, [from, to])
  await drag(page, points[0], points[1])
}

type Point = { x: number; y: number }
async function drag(page: Page, from: Point, to: Point) {
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps: 8 })
  await page.mouse.up()
}

async function center(locator: Locator): Promise<Point> {
  const box = await locator.boundingBox()
  if (!box) throw new Error('ドラッグするセルが表示されていません。')
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

function tableFixture(): BlockNode<true> {
  return {
    type: 'table', header: { metadata: { key: key() }, settings: {} },
    body: { rows: [['左上', ''], ['左下', '右下']].map(row => ({
      type: 'table_row', key: key(),
      cols: row.map(value => ({
        type: 'table_cell', key: key(),
        children: [{ type: 'paragraph', key: key(),
          children: value === '左上' ? [{ type: 'strong', key: key(), children: [text(value)] }]
            : value ? [text(value)] : [],
        }],
      })),
    })) },
  }
}

type StoredNode = {
  href?: string; type: string; key?: string; anchor?: string; children?: StoredNode[]
  header?: { metadata: { key: string } }; body?: { rows: StoredNode[] }; cols?: StoredNode[]
}
function checkStoredNodes(root: StoredNode) {
  const keys = new Set<string>()
  const links: string[] = []
  function visit(node: StoredNode) {
    if (node.type === 'dummy') return
    const id = node.key ?? node.anchor ?? node.header?.metadata.key ?? ''
    expect(id).toMatch(/^[A-Za-z0-9_-]{11}$/)
    expect(keys.has(id)).toBe(false)
    keys.add(id)
    if (node.type === 'link' && node.href) links.push(node.href)
    node.children?.forEach(visit)
    node.body?.rows.forEach(visit)
    node.cols?.forEach(visit)
  }
  visit(root)
  return links
}

test('Chromiumで鍵ファイル再ログイン後に文書と見出しのリンクをコピー・貼り付け・移動する',
  async ({ page, browserName }, info) => {
    test.skip(info.project.name !== 'fjall' || browserName !== 'chromium', 'Chromium と Fjall の受入試験')
    const harness = await startHarness('fjall', { emailDelivery: false })
    try {
      await test.step('ML-DSA-87で新規登録し、保存した鍵を確認してログアウト・再ログインする', async () => {
        await registerAndLogIn(page, harness.url)
      })
      const fixture = await test.step('検証用Book、リンク元Page、リンク先Pageを用意する', async () => {
        await harness.seed(owner)
        await page.reload()
        await expect(row(page, book.title)).toBeVisible()
        const sourceEntry = await createPage(page, source)
        const targetEntry = await createPage(page, destination)
        const anchor = key()
        await replaceStoredBody(page, sourceEntry, [paragraph(), paragraph(), paragraph(), paragraph(), tableFixture()])
        await replaceStoredBody(page, targetEntry, [
          paragraph('選択状態の確認'),
          ...Array.from({ length: 30 }, (_, n) => paragraph(`見出しより前の段落 ${n + 1}`)),
          { type: 'section', anchor, heading: { level: 2, title: targetHeading }, children: [paragraph('参照先の本文')] },
          ...Array.from({ length: 20 }, (_, n) => paragraph(`見出しより後の段落 ${n + 1}`)),
        ])
        await page.reload()
        const url = new URL('/', harness.url)
        url.searchParams.set('read', `${owner}/sousarc/${book.id}/${destination.id}`)
        return { sourceEntry, targetEntry, anchor, documentUrl: url.href }
      })
      await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: harness.url })
      const { sourceEntry, targetEntry, anchor, documentUrl } = fixture
      const href = 'sarcdoc:' + targetEntry.key
      const sectionHref = href + '#' + anchor
      const headingUrl = documentUrl + '#' + anchor
      const body = bodyEditor(page)
      const paragraphs = body.locator('section > p')
      const sourceReader = article(page, source.title)
      const targetReader = article(page, destination.title)
      const readerHeading = targetReader.locator(`[data-anchor="${anchor}"] > h2`)
      const editorHeading = body.locator(`[data-anchor="${anchor}"] > h2`)

      const sourceTab = await test.step('ツリーからCtrl+Cでコピーし、Ctrl+Vで文書名のリンクを挿入する', async () => {
        await row(page, source.title).dblclick()
        await expect(sourceReader).toHaveAttribute('aria-busy', 'false')
        await edit(page, '基本')
        const tab = await currentTab(page)
        await writeClipboard(page, 'コピー前')
        await row(page, destination.title).click()
        await page.keyboard.press('ControlOrMeta+c')
        await expect.poll(() => readClipboard(page)).toBe(documentUrl)
        await expect(tab).toHaveAttribute('aria-selected', 'true')
        await paragraphs.first().click()
        await page.keyboard.press('ControlOrMeta+v')
        const inserted = paragraphs.first().getByRole('link', { name: destination.title, exact: true })
        await expect(inserted).toHaveAttribute('href', href)
        await expect(paragraphs.first()).toHaveText(destination.title)
        return tab
      })

      const { targetTab, copiedHeadingUrl } = await test.step('閲覧画面の見出しメニューからアンカー付きURLをコピーする', async () => {
        await button(page, '新しいタブを開く').click()
        await row(page, destination.title).dblclick()
        await expect(targetReader).toHaveAttribute('aria-busy', 'false')
        await expect(readerHeading).toHaveText(targetHeading)
        await expect(readerHeading).not.toBeInViewport()
        await header(page).getByText(destination.title, { exact: true }).click({ button: 'right' })
        await expect(page.getByRole('menu').first()).toBeVisible()
        await expect(menuItem(page, copyHeadingLabel)).toHaveCount(0)
        await page.keyboard.press('Escape')
        const copiedHeadingUrl = await copyHeading(page, readerHeading, headingUrl)
        return { targetTab: await currentTab(page), copiedHeadingUrl }
      })

      await test.step('日本語をマウスで範囲選択し、装飾を残して見出しリンクを貼り付ける', async () => {
        await sourceTab.click()
        const japanese = paragraphs.nth(1)
        await japanese.click()
        await page.keyboard.insertText(japaneseLine)
        await expect(japanese).toHaveText(japaneseLine)
        await dragText(page, japanese, 5, 10)
        await expect.poll(() => selection(page)).toBe(selectedJapanese)
        await page.keyboard.press('ControlOrMeta+c')
        await expect.poll(() => readClipboard(page)).toBe(selectedJapanese)
        await page.keyboard.press('ControlOrMeta+b')
        await expect(japanese.locator('strong')).toHaveText(selectedJapanese)
        await expect.poll(() => selection(page)).toBe(selectedJapanese)
        await writeClipboard(page, copiedHeadingUrl)
        await page.keyboard.press('ControlOrMeta+v')
        await expect(japanese.getByRole('link')).toHaveText(selectedJapanese)
        await expect(japanese.getByRole('link')).toHaveAttribute('href', sectionHref)
        await expect(japanese.locator('strong')).toHaveText(selectedJapanese)
        await expect(japanese).toHaveText(japaneseLine)
      })

      await test.step('外部URLをメニューで貼り付け、書式なし貼り付けでは平文を維持する', async () => {
        await writeClipboard(page, external)
        const paragraph = paragraphs.nth(2)
        await paragraph.click({ button: 'right' })
        await menuItem(page, '貼り付け').click()
        await expect(paragraph.getByRole('link')).toHaveAttribute('href', external)
        await expect(paragraph).toHaveText(external)
        const plain = paragraphs.nth(3)
        await plain.click({ button: 'right' })
        await menuItem(page, '書式なし貼り付け').click()
        await expect(plain).toHaveText(external)
        await expect(plain.getByRole('link')).toHaveCount(0)
      })

      await test.step('複数の表セルにアンカー付き内部リンクを適用して取り消し・やり直しを確認する', async () => {
        await writeClipboard(page, sectionHref)
        const table = body.getByRole('table')
        const cells = table.locator('td')
        await expect(cells).toHaveText(['左上', '', '左下', '右下'])
        await table.scrollIntoViewIfNeeded()
        await drag(page, await center(cells.first().locator('[data-ssdf-text]')), await center(cells.last()))
        await expect(table.locator('.table-cell-selected')).toHaveText(['左上', '', '左下', '右下'])
        await page.keyboard.press('ControlOrMeta+v')
        const links = cells.locator('a')
        await expect(links).toHaveText(['左上', '左下', '右下'])
        await expect(cells.nth(1)).toHaveText('')
        for (const link of await links.all()) await expect(link).toHaveAttribute('href', sectionHref)
        await expect(table.locator('strong')).toHaveText('左上')
        await page.keyboard.press('ControlOrMeta+z')
        await expect(links).toHaveCount(0)
        await expect(cells).toHaveText(['左上', '', '左下', '右下'])
        await page.keyboard.press('ControlOrMeta+Shift+z')
        await expect(links).toHaveText(['左上', '左下', '右下'])
      })

      await test.step('保存したSSDFのUUIDリンク、アンカー、装飾を調べ、再読み込みして確認する', async () => {
        await save(page, sourceEntry)
        const stored = await snapshot(page, sourceEntry.key)
        expect(stored.body).not.toBeNull()
        expect(checkStoredNodes(stored.body!['doc-root'])).toEqual([href, sectionHref, external, sectionHref, sectionHref, sectionHref])
        await view(page, source.title)
        await page.reload()
        await expect(sourceReader).toHaveAttribute('aria-busy', 'false')
        await expect(sourceReader.getByRole('link', { name: destination.title, exact: true })).toHaveAttribute('href', href)
        await expect(sourceReader.getByRole('link', { name: selectedJapanese, exact: true })).toHaveAttribute('href', sectionHref)
        await expect(sourceReader.locator('p').nth(1).locator('strong')).toHaveText(selectedJapanese)
        await expect(sourceReader.locator('p').nth(1)).toHaveText(japaneseLine)
        await expect(sourceReader.getByRole('link', { name: external, exact: true })).toHaveAttribute('href', external)
        await expect(sourceReader.locator('td')).toHaveText(['左上', '', '左下', '右下'])
        await expect(sourceReader.locator('td a')).toHaveText(['左上', '左下', '右下'])
        await expect(sourceReader.locator('td strong')).toHaveText('左上')
      })

      await test.step('編集中の保存済み見出しだけをコピーし、保存直後の見出しもコピーする', async () => {
        await targetTab.click()
        await expect(targetReader).toHaveAttribute('aria-busy', 'false')
        await edit(page, '基本')
        await copyHeading(page, editorHeading, headingUrl)

        await paragraphs.last().click()
        await page.keyboard.press('End')
        await page.keyboard.press('Enter')
        await page.keyboard.insertText('## ' + draftHeading)
        await page.keyboard.press('Enter')
        const draft = body.getByRole('heading', { name: draftHeading, exact: true })
        await expect(draft).toBeVisible()
        await draft.click({ button: 'right' })
        await expect(page.getByRole('menu').first()).toBeVisible()
        await expect(menuItem(page, copyHeadingLabel)).toHaveCount(0)
        await page.keyboard.press('Escape')
        await save(page, targetEntry)
        const savedAnchor = await draft.evaluate(node => node.closest('[data-anchor]')?.getAttribute('data-anchor'))
        expect(savedAnchor).toMatch(/^[A-Za-z0-9_-]{11}$/)
        await copyHeading(page, draft, documentUrl + '#' + savedAnchor)
      })

      await test.step('内部リンクから編集中のタブに戻り、位置・選択・下書き・履歴を確認する', async () => {
        const draft = '編集中の下書き'
        const first = paragraphs.first()
        await first.click()
        await page.keyboard.press('Home')
        await page.keyboard.press('Shift+End')
        await page.keyboard.insertText(draft)
        await page.keyboard.press('Home')
        await page.keyboard.press('Shift+End')
        await expect.poll(() => selection(page)).toBe(draft)
        await expect(editorHeading).not.toBeInViewport()

        await sourceTab.click()
        const link = sourceReader.getByRole('link', { name: selectedJapanese, exact: true })
        await link.click()
        await expect(targetTab).toHaveAttribute('aria-selected', 'true')
        await expect(editorHeading).toBeInViewport()
        await expect(first).toHaveText(draft)
        await body.evaluate((element: HTMLElement) => element.focus({ preventScroll: true }))
        await expect.poll(() => selection(page)).toBe(draft)
        await page.keyboard.press('ControlOrMeta+z')
        await expect(first).toHaveText('選択状態の確認')
        await page.keyboard.press('ControlOrMeta+Shift+z')
        await expect(first).toHaveText(draft)
        await save(page, targetEntry)
        await view(page, destination.title)
      })

      await test.step('SSDFリンク、閲覧URLの直接表示、再読み込みで同じ見出しへ移動する', async () => {
        await sourceTab.click()
        await sourceReader.getByRole('link', { name: selectedJapanese, exact: true }).click()
        await expect(readerHeading).toBeInViewport()
        const direct = await page.context().newPage()
        try {
          const heading = article(direct, destination.title).locator(`[data-anchor="${anchor}"] > h2`)
          await direct.goto(copiedHeadingUrl)
          await expect(direct).toHaveURL(copiedHeadingUrl)
          await expect(heading).toBeInViewport()
          await heading.hover()
          await direct.mouse.wheel(0, -5000)
          await expect(heading).not.toBeInViewport()
          await direct.reload()
          await expect(direct).toHaveURL(copiedHeadingUrl)
          await expect(heading).toBeInViewport()
        } finally {
          await direct.close()
        }
      })
    } finally {
      await harness.close()
    }
  })
