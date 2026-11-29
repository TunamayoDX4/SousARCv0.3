import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { expect, test } from '@playwright/test'
import type { Page } from '@playwright/test'
import { parseReviewCorpus } from '../../src/review/schema.ts'
import { openEditor } from './helpers.ts'

const dataDirectory = new URL('../../../../../../doc/review/', import.meta.url)
const reviews = parseReviewCorpus(['gui-ownership.json', 'document-editing.json', 'platform-api.json']
  .map((file) => JSON.parse(readFileSync(new URL(file, dataDirectory), 'utf8'))))
const findings = reviews.flatMap((review) => review.findings)
const first = findings[0]

async function openReview(page: Page) {
  const response = await page.goto('/implementation-review/')
  expect(response?.status()).toBe(200)
  await expect(page.getByRole('heading', { level: 1, name: 'v3実装資料', exact: true })).toBeVisible()
  await expect(page.locator('.review-finding')).toHaveCount(findings.length)
}

test('review link opens an independent tab and keeps every original draft and layout', async ({ page }) => {
  const { panel, body } = await openEditor(page)
  const title = panel.getByRole('textbox', { name: '文書タイトル', exact: true })
  await title.fill('資料を読んでも残る仮タイトル')
  await body.fill('資料を読んでも残る本の仮本文')
  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await body.fill('資料を読んでも残る文化の仮本文')
  const originalUrl = page.url()
  const rootDisplay = await page.locator('#root').evaluate((element) => getComputedStyle(element).display)
  await page.getByRole('button', { name: '通知、未読8件', exact: true }).click()
  const link = page.getByRole('link', { name: /v3実装資料/ })
  await expect(link).toHaveAttribute('href', '/implementation-review/')
  await expect(link).toHaveAttribute('target', '_blank')
  await expect(link).toHaveAttribute('rel', 'noopener noreferrer')
  await expect(link).toHaveAccessibleDescription(/別タブで開きます/)
  const popupPromise = page.waitForEvent('popup')
  await link.click()
  const popup = await popupPromise
  await expect(popup.getByRole('heading', { level: 1 })).toHaveText('v3実装資料')
  expect(await popup.evaluate(() => window.opener)).toBeNull()
  await popup.getByLabel('全文検索', { exact: true }).fill('下書き')
  await popup.reload()
  await expect(popup.getByRole('heading', { level: 1 })).toHaveText('v3実装資料')
  await expect(body).toHaveText('資料を読んでも残る文化の仮本文')
  await page.getByRole('button', { name: 'スプライト設定を開く', exact: true }).click()
  await expect(body).toHaveText('資料を読んでも残る本の仮本文')
  await expect(title).toHaveValue('資料を読んでも残る仮タイトル')
  expect(page.url()).toBe(originalUrl)
  expect(await page.locator('#root').evaluate((element) => getComputedStyle(element).display)).toBe(rootDisplay)
  expect(await page.evaluate(() => [...document.styleSheets].some((sheet) => [...sheet.cssRules].some((rule) => rule.cssText.includes('.implementation-review'))))).toBe(false)
  await popup.close()
  await page.reload()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
})

test('direct entry shows canonical counts, provenance, stable anchors and research links after reload', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await openReview(page)
  await expect(page.getByRole('status')).toContainText(`全${findings.length}件中、${findings.length}件を表示`)
  for (const [kind, label] of [['missing', '不足'], ['contradiction', '矛盾'], ['clarification', '要明確化']]) {
    const metric = page.locator('.review-metrics > div').filter({ has: page.locator('dt', { hasText: label }) })
    await expect(metric.locator('strong')).toHaveText(String(findings.filter((finding) => finding.kind === kind).length))
  }
  await expect(page.locator('.review-maturity')).toContainText('idea')
  await expect(page.locator('.review-maturity')).toContainText('今回の提案で、採用は未決定')
  const unrelatedFile = fileURLToPath(new URL('AGENTS.md', new URL('../../', dataDirectory)))
  const unrelatedResponse = await page.request.get(`/@fs/${unrelatedFile}`)
  expect([403, 404]).toContain(unrelatedResponse.status())
  await page.locator(`#review-results a[href="#${first.id}"]`).click()
  await expect(page).toHaveURL(new RegExp(`#${first.id}$`))
  await expect(page.locator(`#${first.id}`)).toBeFocused()
  await page.reload()
  await expect(page.locator(`#${first.id}`)).toBeFocused()
  const detail = page.locator(`#${first.id}`)
  await expect(detail).toContainText(first.summary)
  await expect(detail).toContainText(first.impact)
  await expect(detail).toContainText(first.decisionNeeded)
  await detail.locator('summary').click()
  for (const sourceId of first.sourceIds) {
    const source = reviews[0].sources.find((source) => source.id === sourceId)!
    const evidence = detail.locator('.review-source').filter({ hasText: sourceId })
    await expect(evidence).toContainText(source.title)
    await expect(evidence.locator('time')).toHaveAttribute('datetime', source.checkedAt)
    if (source.heading) await expect(evidence).toContainText(source.heading)
    if (source.itemId) {
      await expect(evidence).toContainText(source.itemId)
      await expect(evidence).toContainText('idea')
      await expect(evidence.locator('a')).toHaveCount(0)
    }
  }
  await page.goto(`/implementation-review/#document-editing-save-lifecycle`)
  await expect(page.locator('#document-editing-save-lifecycle')).toBeFocused()
  await page.reload()
  await expect(page.locator('#document-editing-save-lifecycle')).toBeFocused()
  await page.locator('.review-jump-nav').getByRole('link', { name: /AI調査案一覧/ }).click()
  await expect(page).toHaveURL(/#ai-research$/)
  await page.locator('.review-research-index a').first().click()
  await expect(page).toHaveURL(new RegExp(`#${first.id}-research-1$`))
  await expect(page.locator(`#${first.id}-research-1`)).toBeFocused()
  await expect(page.locator(`#${first.id}-research-1`)).toContainText(first.aiResearch[0].method)
  await expect(page.getByRole('img', { name: '責務分離の推奨境界', exact: true })).toHaveCount(1)
  await expect(page.getByRole('img', { name: '判断を進める順序の提案', exact: true })).toHaveCount(1)
  const missingDiagramTargets = await page.locator('#diagrams a').evaluateAll((links) =>
    links.map((link) => (link as HTMLAnchorElement).hash.slice(1)).filter((id) => !document.getElementById(id)))
  expect(missingDiagramTargets).toEqual([])
  expect(errors).toEqual([])
})

test('bookmarks to resolved and merged issues reach their current explanation', async ({ page }) => {
  for (const [previous, current] of [
    ['gui-ownership-terminology-scope', 'review-changes'],
    ['document-editing-save-recovery-research-1', 'document-editing-concurrent-update'],
    ['platform-api-handle-lifetime', 'feature-platform-api'],
  ]) {
    await page.goto(`/implementation-review/#${previous}`)
    await expect(page).toHaveURL(new RegExp(`#${current}$`))
    await expect(page.locator(`[id="${current}"]`)).toBeFocused()
  }
})

test('書き込み仕様と適用調査を固定リンク・検索から開き、正本の実装指針を取得できる', async ({ page }) => {
  await openReview(page)
  const topics = page.getByRole('navigation', { name: '書き込み仕様と適用調査' })
  for (const [name, id] of [
    ['Pageの外部書き込み', 'platform-api-page-write'],
    ['原本と作業版の差分', 'document-editing-protected-merge'],
    ['Book・Story・辞書の適用調査', 'gui-ownership-related-writes'],
    ['Tagの適用調査', 'gui-ownership-tag-application'],
  ]) {
    await topics.getByRole('link', { name, exact: true }).click()
    await expect(page.locator(`#${id}`)).toBeFocused()
  }
  await page.reload()
  const tag = page.locator('#gui-ownership-tag-application')
  await expect(tag).toBeFocused()
  await page.getByLabel('全文検索', { exact: true }).fill('マーク中の登録枠')
  await expect(tag).toBeVisible()
  await expect(page.locator('#platform-api-page-write')).toHaveCount(0)
  await tag.locator('summary').click()
  const reference = tag.locator('.review-source').filter({ hasText: 'リポジトリの実装指針' })
  await expect(reference).toContainText('他の文書種別への適用調査')
  const downloadEvent = page.waitForEvent('download')
  await reference.getByRole('link', { name: '実装指針をダウンロード（Markdown）' }).click()
  const download = await downloadEvent
  expect(download.suggestedFilename()).toBe('frontend-implementation.md')
  const guide = readFileSync(new URL('../frontend-implementation.md', dataDirectory), 'utf8')
  expect(readFileSync((await download.path())!, 'utf8')).toBe(guide)
  const headings = new Set(guide.split('\n').filter((line) => /^#{1,6} /.test(line)).map((line) => line.replace(/^#{1,6} /, '')))
  for (const { sources } of reviews) {
    for (const source of sources.filter((item) => item.kind === 'guide')) {
      expect(headings.has(source.heading!)).toBe(true)
    }
  }
  const sibling = fileURLToPath(new URL('../README.md', dataDirectory))
  expect([403, 404]).toContain((await page.request.get(`/@fs/${sibling}`)).status())
})

test('Japanese substring search and combined feature and kind filters update the index, detail and AI list', async ({ page }) => {
  await openReview(page)
  const feature = page.getByLabel('機能', { exact: true })
  const kind = page.getByLabel('分類', { exact: true })
  const query = page.getByLabel('全文検索', { exact: true })
  await feature.selectOption('gui-ownership')
  await kind.selectOption(first.kind)
  const inCategory = reviews[0].findings.filter((finding) => finding.kind === first.kind)
  await expect(page.locator('.review-finding')).toHaveCount(inCategory.length)
  await expect(page.locator('#review-results a')).toHaveCount(inCategory.length)
  await query.fill(first.title)
  await expect(page.locator('#review-results a')).toHaveCount(1)
  await expect(page.locator('.review-finding')).toHaveAttribute('id', first.id)
  await expect(page.locator('.review-research-index a')).toHaveCount(first.aiResearch.length)
  await page.getByRole('button', { name: '条件をクリア', exact: true }).click()
  await query.fill('下書き')
  const draftFinding = findings.find((finding) => finding.title.includes('下書き') || finding.summary.includes('下書き'))!
  await expect(page.locator(`#review-results a[href="#${draftFinding.id}"]`)).toBeVisible()
  await expect(page.locator(`#${draftFinding.id}`)).toBeVisible()
  await query.fill(first.aiResearch[0].deliverable)
  await expect(page.locator(`#${first.id}`)).toHaveCount(1)
  await query.fill('正本に存在しない検索語012345')
  await expect(page.getByRole('heading', { name: '該当する項目はありません', exact: true })).toBeVisible()
  await expect(page.locator('.review-finding')).toHaveCount(0)
  await expect(page.locator('#ai-research')).toContainText('現在の条件に合う調査案はありません')
  await page.getByRole('button', { name: '条件をクリア', exact: true }).click()
  await expect(query).toHaveValue('')
  await expect(feature).toHaveValue('')
  await expect(kind).toHaveValue('')
  await expect(page.locator('.review-finding')).toHaveCount(findings.length)
  // A diagram link must also reveal a finding hidden by the current filter.
  await kind.selectOption('contradiction')
  await page.locator('#diagrams').getByRole('link', { name: 'TSとRust/WASMの契約', exact: true }).click()
  await expect(page.locator('#platform-api-ts-wasm-contract')).toBeFocused()
  await expect(kind).toHaveValue('')
})

test('desktop and 390px layouts keep sources and diagrams inside the page and separate mock CSS', async ({ page }, testInfo) => {
  await openReview(page)
  await expect(page.locator('#root')).toHaveCount(0)
  const desktopStyle = await page.evaluate(() => ({
    bodyHeight: document.body.scrollHeight,
    viewport: innerHeight,
    heading: parseFloat(getComputedStyle(document.querySelector('h1')!).fontSize),
    mockStyle: [...document.styleSheets].some((sheet) => [...sheet.cssRules].some((rule) => rule.cssText.includes('#root > header'))),
  }))
  expect(desktopStyle.bodyHeight).toBeGreaterThan(desktopStyle.viewport)
  expect(desktopStyle.heading).toBeGreaterThan(32)
  expect(desktopStyle.mockStyle).toBe(false)
  await page.screenshot({ path: testInfo.outputPath('review-desktop.png') })
  // Native controls and the skip link work without pointer input.
  await page.keyboard.press('Tab')
  await expect(page.getByRole('link', { name: '本文へ移動', exact: true })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('#review-main')).toBeFocused()
  await page.getByLabel('全文検索', { exact: true }).focus()
  await page.keyboard.type('Tag')
  await page.keyboard.press('Tab')
  await expect(page.getByLabel('機能', { exact: true })).toBeFocused()
  await page.getByRole('button', { name: '条件をクリア', exact: true }).click()
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto(`/implementation-review/#${first.id}`)
  await expect(page.locator(`#${first.id}`)).toBeFocused()
  await page.locator(`#${first.id} summary`).click()
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  expect(await page.getByLabel('全文検索', { exact: true }).evaluate((element) => element.getBoundingClientRect().width)).toBeGreaterThan(250)
  await page.screenshot({ path: testInfo.outputPath('review-narrow-detail.png') })
  await page.locator('.review-jump-nav').getByRole('link', { name: '責務・判断の図', exact: true }).click()
  const scroller = page.locator('.review-diagram-scroll').first()
  await scroller.focus()
  expect(await scroller.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true)
  await page.keyboard.press('ArrowRight')
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  await page.screenshot({ path: testInfo.outputPath('review-narrow-diagram.png') })
  await page.goto('/implementation-review/')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await page.screenshot({ path: testInfo.outputPath('review-narrow-overview.png') })
})
