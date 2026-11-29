import { expect, test } from '@playwright/test'
import { ready } from './helpers.ts'
import type { Locator, Page } from '@playwright/test'

async function bounds(locator: Locator) {
  return (await locator.boundingBox())!
}

async function drag(page: Page, divider: Locator, dx: number, dy = 0) {
  const box = await bounds(divider)
  const x = box.x + box.width / 2
  const y = box.y + box.height / 2
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + dx, y + dy, { steps: 8 })
  await page.mouse.up()
}

test('paired borders enclose a 0.125rem gap and both side panes resize independently', async ({ page }, testInfo) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await ready(page)
  const left = page.getByRole('separator', { name: 'ナビゲーションと本文の境界', exact: true })
  const right = page.getByRole('separator', { name: '本文とチャットの境界', exact: true })
  const style = await left.evaluate((element) => {
    const css = getComputedStyle(element)
    return { rem: parseFloat(getComputedStyle(document.documentElement).fontSize),
      width: element.getBoundingClientRect().width,
      start: css.borderLeftWidth, end: css.borderRightWidth, cursor: css.cursor }
  })
  expect(style.start).toBe('1px')
  expect(style.end).toBe('1px')
  expect(style.width - 2).toBeCloseTo(style.rem * 0.125, 1)
  expect(style.cursor).toBe('col-resize')
  await expect(left).toHaveAttribute('aria-orientation', 'vertical')

  const nav = page.locator('#doc-nav')
  const main = page.locator('main')
  const chat = page.locator('#side-chat')
  const initial = { nav: await bounds(nav), main: await bounds(main), chat: await bounds(chat) }
  await drag(page, left, 90)
  expect((await bounds(nav)).width).toBeCloseTo(initial.nav.width + 90, 0)
  expect((await bounds(main)).width).toBeCloseTo(initial.main.width - 90, 0)
  expect((await bounds(chat)).width).toBeCloseTo(initial.chat.width, 0)
  await drag(page, right, -60)
  expect((await bounds(chat)).width).toBeCloseTo(initial.chat.width + 60, 0)
  expect((await bounds(nav)).width).toBeCloseTo(initial.nav.width + 90, 0)
  expect((await bounds(main)).width).toBeCloseTo(initial.main.width - 150, 0)
  await expect(page.locator('[data-resizing]')).toHaveCount(0)
  await expect(left).toHaveAttribute('aria-valuetext', /ナビゲーション 378px/)
  await page.screenshot({ path: testInfo.outputPath('resized-panes.png') })
  expect(errors).toEqual([])
})

test('double clicking a side divider restores its default width while preserving the other side and drafts', async ({ page }) => {
  await ready(page)
  const left = page.getByRole('separator', { name: 'ナビゲーションと本文の境界', exact: true })
  const right = page.getByRole('separator', { name: '本文とチャットの境界', exact: true })
  const nav = page.locator('#doc-nav')
  const main = page.locator('main')
  const chat = page.locator('#side-chat')
  const initial = { nav: await bounds(nav), main: await bounds(main), chat: await bounds(chat) }
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  const title = page.getByRole('textbox', { name: '文書タイトル', exact: true })
  await title.fill('サイズを戻しても保持するタイトル')
  await drag(page, left, 90)
  await drag(page, right, -60)

  await left.dblclick()
  expect((await bounds(nav)).width).toBeCloseTo(initial.nav.width, 0)
  expect((await bounds(chat)).width).toBeCloseTo(initial.chat.width + 60, 0)
  expect((await bounds(main)).width).toBeCloseTo(initial.main.width - 60, 0)
  await right.dblclick()
  expect((await bounds(nav)).width).toBeCloseTo(initial.nav.width, 0)
  expect((await bounds(chat)).width).toBeCloseTo(initial.chat.width, 0)
  expect((await bounds(main)).width).toBeCloseTo(initial.main.width, 0)
  await expect(title).toHaveValue('サイズを戻しても保持するタイトル')
  await expect(page.locator('[data-resizing]')).toHaveCount(0)

  // The restored preference also survives hiding and reopening the pane.
  await page.getByRole('button', { name: 'ナビゲーションを閉じる', exact: true }).click()
  await page.getByRole('button', { name: 'ナビゲーションを開く', exact: true }).click()
  expect((await bounds(nav)).width).toBeCloseTo(initial.nav.width, 0)
  await drag(page, left, 30)
  expect((await bounds(nav)).width).toBeCloseTo(initial.nav.width + 30, 0)
})

test('resized widths and editor drafts survive hiding and reopening both panes', async ({ page }) => {
  await ready(page)
  const left = page.getByRole('separator', { name: 'ナビゲーションと本文の境界', exact: true })
  const right = page.getByRole('separator', { name: '本文とチャットの境界', exact: true })
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  const title = page.getByRole('textbox', { name: '文書タイトル', exact: true })
  const body = page.getByRole('textbox', { name: '本文の仮編集', exact: true })
  await title.fill('幅を変えても保持するタイトル')
  await body.fill('幅を変えても保持する本文')
  await drag(page, left, 70)
  await drag(page, right, 40)
  const navWidth = (await bounds(page.locator('#doc-nav'))).width
  const chatWidth = (await bounds(page.locator('#side-chat'))).width
  await page.getByRole('button', { name: 'ナビゲーションを閉じる', exact: true }).click()
  await expect(left).toHaveCount(0)
  await page.getByRole('button', { name: 'チャットを閉じる', exact: true }).click()
  await expect(page.getByRole('separator')).toHaveCount(0)
  expect((await bounds(page.locator('main'))).width).toBe(page.viewportSize()!.width)
  await page.getByRole('button', { name: 'ナビゲーションを開く', exact: true }).click()
  await page.getByRole('button', { name: 'チャットを開く', exact: true }).click()
  expect((await bounds(page.locator('#doc-nav'))).width).toBeCloseTo(navWidth, 0)
  expect((await bounds(page.locator('#side-chat'))).width).toBeCloseTo(chatWidth, 0)
  await expect(title).toHaveValue('幅を変えても保持するタイトル')
  await expect(body).toHaveText('幅を変えても保持する本文')
})

test('keyboard resizing follows the axis, exposes limits, and keeps the main pane usable', async ({ page }) => {
  await ready(page)
  const left = page.getByRole('separator', { name: 'ナビゲーションと本文の境界', exact: true })
  const nav = page.locator('#doc-nav')
  const main = page.locator('main')
  const rem = await page.locator('html').evaluate((element) => parseFloat(getComputedStyle(element).fontSize))
  const width = (await bounds(nav)).width
  await left.focus()
  await left.press('ArrowUp')
  expect((await bounds(nav)).width).toBeCloseTo(width, 0)
  await left.press('ArrowRight')
  expect((await bounds(nav)).width).toBeCloseTo(width + 8, 0)
  await left.press('Shift+ArrowLeft')
  expect((await bounds(nav)).width).toBeCloseTo(width - 24, 0)
  await left.press('Home')
  expect((await bounds(nav)).width).toBeCloseTo(8 * rem, 0)
  await left.press('End')
  expect((await bounds(main)).width).toBeCloseTo(12 * rem, 0)
  await expect(left).toBeFocused()
  // ResizeObserver updates the accessible value after the rendered pane width changes.
  await expect.poll(() => left.evaluate((element) =>
    element.getAttribute('aria-valuenow') === element.getAttribute('aria-valuemax'))).toBe(true)

  // Dragging beyond the other pane's space also stops at its minimum.
  await drag(page, left, 300)
  expect((await bounds(main)).width).toBeCloseTo(12 * rem, 0)
})

test('large preferred sizes adapt to smaller windows and restore when space returns', async ({ page }) => {
  await ready(page)
  await drag(page, page.getByRole('separator', { name: 'ナビゲーションと本文の境界', exact: true }), 400)
  const preferred = (await bounds(page.locator('#doc-nav'))).width
  for (const width of [1024, 720, 320]) {
    await page.setViewportSize({ width, height: 720 })
    const workspace = await bounds(page.locator('.app-workspace'))
    const main = await bounds(page.locator('main'))
    const chat = await bounds(page.locator('#side-chat'))
    expect(workspace.width).toBe(width)
    expect(main.width).toBeGreaterThan(0)
    expect(chat.x + chat.width).toBeCloseTo(width, 0)
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  expect((await bounds(page.locator('#doc-nav'))).width).toBeCloseTo(preferred, 0)
})

test('right click does not resize and pointer cancellation clears drag state', async ({ page }) => {
  await ready(page)
  const left = page.getByRole('separator', { name: 'ナビゲーションと本文の境界', exact: true })
  const navWidth = (await bounds(page.locator('#doc-nav'))).width
  await left.click({ button: 'right' })
  await expect(page.locator('[data-resizing]')).toHaveCount(0)
  expect((await bounds(page.locator('#doc-nav'))).width).toBe(navWidth)

  const box = await bounds(left)
  await page.mouse.move(box.x + box.width / 2, box.y + 50)
  await page.mouse.down()
  await expect(page.locator('.app-workspace')).toHaveAttribute('data-resizing', 'columns')
  await left.dispatchEvent('pointercancel', { pointerId: 1, isPrimary: true })
  await page.mouse.up()
  await expect(page.locator('[data-resizing]')).toHaveCount(0)
  await drag(page, left, 30)
  expect((await bounds(page.locator('#doc-nav'))).width).toBeCloseTo(navWidth + 30, 0)
})

test('the same component resizes horizontal and nested vertical dividers without disturbing other tracks', async ({ page }, testInfo) => {
  await page.goto('/tests/browser/fixtures/split-layout.html')
  const horizontal = page.getByRole('separator', { name: '上ペインと下ペインの境界', exact: true })
  const vertical = page.getByRole('separator', { name: '左ペインと中央ペインの境界', exact: true })
  const upper = page.locator('[data-pane-id="upper"]')
  const lower = page.locator('[data-pane-id="lower"]')
  const left = page.locator('[data-pane-id="left"]')
  const middle = page.locator('[data-pane-id="middle"]')
  const right = page.locator('[data-pane-id="right"]')
  await expect(horizontal).toHaveAttribute('aria-orientation', 'horizontal')
  const css = await horizontal.evaluate((element) => {
    const style = getComputedStyle(element)
    return { start: style.borderTopWidth, end: style.borderBottomWidth, cursor: style.cursor }
  })
  expect(css).toEqual({ start: '1px', end: '1px', cursor: 'row-resize' })
  const initial = { upper: await bounds(upper), lower: await bounds(lower), left: await bounds(left),
    middle: await bounds(middle), right: await bounds(right) }
  await page.getByRole('textbox', { name: '保持する入力', exact: true }).fill('入れ子の分割後も保持')
  await drag(page, horizontal, 150, 100)
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height + 100, 0)
  expect((await bounds(lower)).height).toBeCloseTo(initial.lower.height - 100, 0)
  expect((await bounds(left)).width).toBeCloseTo(initial.left.width, 0)
  await drag(page, vertical, 60, 50)
  expect((await bounds(left)).width).toBeCloseTo(initial.left.width + 60, 0)
  expect((await bounds(middle)).width).toBeCloseTo(initial.middle.width - 60, 0)
  expect((await bounds(right)).width).toBeCloseTo(initial.right.width, 0)
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height + 100, 0)
  await horizontal.press('ArrowRight')
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height + 100, 0)
  await horizontal.press('Shift+ArrowUp')
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height + 68, 0)
  await horizontal.press('ArrowDown')
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height + 76, 0)
  await expect(page.getByRole('textbox', { name: '保持する入力', exact: true })).toHaveValue('入れ子の分割後も保持')
  await expect(page.locator('[data-resizing]')).toHaveCount(0)
  await page.screenshot({ path: testInfo.outputPath('nested-rows-and-columns.png') })
})

test('double clicking restores configured horizontal flex weights and nested defaults independently', async ({ page }) => {
  await page.goto('/tests/browser/fixtures/split-layout.html')
  const horizontal = page.getByRole('separator', { name: '上ペインと下ペインの境界', exact: true })
  const vertical = page.getByRole('separator', { name: '左ペインと中央ペインの境界', exact: true })
  const upper = page.locator('[data-pane-id="upper"]')
  const lower = page.locator('[data-pane-id="lower"]')
  const left = page.locator('[data-pane-id="left"]')
  const middle = page.locator('[data-pane-id="middle"]')
  const right = page.locator('[data-pane-id="right"]')
  const initial = { upper: await bounds(upper), lower: await bounds(lower), left: await bounds(left),
    middle: await bounds(middle), right: await bounds(right) }
  expect(initial.upper.height / initial.lower.height).toBeCloseTo(2, 1)
  const input = page.getByRole('textbox', { name: '保持する入力', exact: true })
  await input.fill('サイズのリセット後も保持')
  await drag(page, horizontal, 0, 100)
  await drag(page, vertical, 60)

  await vertical.dblclick()
  expect((await bounds(left)).width).toBeCloseTo(initial.left.width, 0)
  expect((await bounds(middle)).width).toBeCloseTo(initial.middle.width, 0)
  expect((await bounds(right)).width).toBeCloseTo(initial.right.width, 0)
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height + 100, 0)
  await horizontal.dblclick()
  expect((await bounds(upper)).height).toBeCloseTo(initial.upper.height, 0)
  expect((await bounds(lower)).height).toBeCloseTo(initial.lower.height, 0)
  expect((await bounds(left)).width).toBeCloseTo(initial.left.width, 0)
  await expect(input).toHaveValue('サイズのリセット後も保持')
  await expect(page.locator('[data-resizing]')).toHaveCount(0)
})
