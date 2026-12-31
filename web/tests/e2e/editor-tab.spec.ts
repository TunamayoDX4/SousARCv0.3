import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type {} from './fixtures/editor-tab.tsx'

let server: ViteDevServer
let origin: string

test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false,
    server: { host: '127.0.0.1', port: 0 }, appType: 'custom', logLevel: 'silent',
  })
  await server.listen()
  origin = server.resolvedUrls!.local[0]
})
test.afterAll(async () => { await server?.close() })

const editor = (page: Page) => page.getByRole('textbox', { name: '本文', exact: true })
const previous = (page: Page) => page.getByRole('button', { name: 'Previous' })
const next = (page: Page) => page.getByRole('button', { name: 'Next' })
const selection = (page: Page) => page.evaluate(() => window.editorTabFixture.selection())
const selectText = (page: Page, text: string, offset = 0) =>
  page.evaluate(({ text, offset }) => window.editorTabFixture.selectText(text, offset), { text, offset })

async function mount(page: Page, example: 'prose' | 'table' | 'arrows' | 'lists' | 'nested') {
  await page.route('**/editor-tab-fixture.html?*', route => route.fulfill({
    contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><button>Previous</button><div class="richtext-stage"></div>' +
      '<button>Next</button><div id="menu"></div><script type="module" src="/tests/e2e/fixtures/editor-tab.tsx"></script>',
  }))
  await page.goto(`${origin}editor-tab-fixture.html?${example}`)
  await expect(editor(page)).toBeVisible()
}

async function tab(page: Page, key: 'Tab' | 'Shift+Tab', text: string, offset = 0) {
  await page.keyboard.press(key)
  await expect(editor(page)).toBeFocused()
  expect(await selection(page)).toMatchObject({ type: 'text', headText: text, headOffset: offset, empty: true, unchanged: true })
}

test('Tab and Shift+Tab keep the body caret in prose and between blocks', async ({ page }) => {
  await mount(page, 'prose')
  for (const text of ['Body paragraph', 'Body heading', 'Quote paragraph', 'Table caption']) {
    await selectText(page, text, 2)
    await tab(page, 'Tab', text, 2)
    await tab(page, 'Shift+Tab', text, 2)
  }
  await page.evaluate(() => window.editorTabFixture.selectGap())
  const gap = await selection(page)
  expect(gap).toMatchObject({ type: 'gapcursor', unchanged: true })
  for (const key of ['Tab', 'Shift+Tab']) {
    await page.keyboard.press(key)
    await expect(editor(page)).toBeFocused()
    expect(await selection(page)).toEqual(gap)
  }
})

test('Tab visits table headers and merged cells once in each direction and stops at both edges', async ({ page }) => {
  await mount(page, 'table')
  await expect(editor(page).getByRole('columnheader')).toHaveCount(2)
  const cells = ['Header A', 'Header B', 'Cell C', 'Cell D', 'Cell E', 'Cell F']
  await selectText(page, cells[0], 2)
  for (const cell of cells.slice(1)) await tab(page, 'Tab', cell)
  for (const cell of cells.slice(0, -1).reverse()) await tab(page, 'Shift+Tab', cell)
  await selectText(page, cells[0], 2)
  await tab(page, 'Shift+Tab', cells[0], 2)
  await selectText(page, cells[5], 2)
  await tab(page, 'Tab', cells[5], 2)
  await expect(editor(page).getByRole('row')).toHaveCount(3)
})

test('Tab starts at the moving end of a table range', async ({ page }) => {
  await mount(page, 'table')
  await selectText(page, 'Header B')
  await page.keyboard.press('Shift+ArrowDown')
  expect(await selection(page)).toMatchObject({ type: 'ssdf-table-range', anchorText: 'Header B', headText: 'Cell E' })
  await tab(page, 'Tab', 'Cell F')
  await selectText(page, 'Cell E')
  await page.keyboard.press('Shift+ArrowUp')
  expect(await selection(page)).toMatchObject({ type: 'ssdf-table-range', anchorText: 'Cell E', headText: 'Header B' })
  await tab(page, 'Shift+Tab', 'Header A')
})

const hoverColors = {
  header: { row: 'rgb(250, 231, 231)', column: 'rgb(251, 247, 216)', cell: 'rgb(214, 232, 249)' },
  odd: { row: 'rgb(253, 245, 245)', column: 'rgb(253, 252, 239)', cell: 'rgb(239, 246, 253)' },
  even: { row: 'rgb(252, 241, 241)', column: 'rgb(253, 250, 232)', cell: 'rgb(230, 241, 251)' },
}

test('hover preserves the header and alternating body shades on both axes', async ({ page }) => {
  await mount(page, 'arrows')
  const rows = editor(page).locator('tr')
  const shades = [hoverColors.header, hoverColors.odd, hoverColors.even]
  for (const [index, shade] of shades.entries()) {
    const cells = rows.nth(index).locator('th, td')
    await cells.last().hover()
    await expect(cells.last()).toHaveCSS('background-color', shade.cell)
    await expect(cells.first()).toHaveCSS('background-color', shade.row)
    for (const [other, target] of shades.entries()) {
      if (other !== index) await expect(rows.nth(other).locator('th, td').last()).toHaveCSS('background-color', target.column)
    }
  }
})

test('hover colors only the cell and its logical row and column, including merged cells', async ({ page }) => {
  await mount(page, 'table')
  const body = editor(page)
  const background = (text: string, color: string) =>
    expect(body.locator('th, td').filter({ hasText: text })).toHaveCSS('background-color', color)
  await body.getByText('Cell D').hover()
  await expect(body.locator('th').first()).toHaveCSS('border-top-color', 'rgb(146, 146, 146)')
  await expect(body.locator('td').first()).toHaveCSS('border-top-color', 'rgb(146, 146, 146)')
  await background('Cell D', hoverColors.odd.cell)
  await background('Cell C', hoverColors.odd.row)
  await background('Cell E', hoverColors.odd.row)
  await background('Header A', hoverColors.header.column)
  await background('Cell F', hoverColors.even.column)
  await background('Header B', 'rgba(63, 183, 63, 0.12)')
  await expect(body.locator('table')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  await body.getByText('Cell F').hover()
  await background('Cell F', hoverColors.even.cell)
  await background('Cell C', hoverColors.odd.row)
  await background('Cell D', hoverColors.odd.column)
  await body.locator('caption').hover()
  await expect(body.locator('[class*="-hover"]')).toHaveCount(0)
  await background('Header A', 'rgba(63, 183, 63, 0.12)')
  await background('Cell D', 'rgba(0, 0, 0, 0)')
  await background('Cell F', 'rgba(63, 183, 63, 0.04)')
  expect(await selection(page)).toMatchObject({ unchanged: true, history: 0 })
})

test('the active cell stays white under hover and follows the keyboard until selection leaves the cell', async ({ page }) => {
  await mount(page, 'arrows')
  const body = editor(page)
  const active = body.locator('.table-cell-active')
  async function checkActive(text: string | RegExp) {
    await expect(active).toHaveText(text)
    await expect(active).toHaveCSS('background-color', 'rgb(255, 255, 255)')
    await expect(active).toHaveCSS('box-shadow', /rgb\(0, 0, 0\).*2px.*inset/)
  }
  const empty = body.locator('td').last()
  const bounds = await empty.boundingBox()
  await empty.click()
  await checkActive('')
  expect(await empty.boundingBox()).toEqual(bounds)
  await page.keyboard.press('Shift+Enter')
  await checkActive(/^Words that wrap/)
  await page.keyboard.press('Enter')
  await checkActive('')
  await page.keyboard.press('Shift+Tab')
  await checkActive('Cell C')
  await expect(empty).toHaveCSS('background-color', hoverColors.even.cell)
  await page.keyboard.press('Shift+ArrowRight')
  await expect(active).toHaveCount(0)
  await expect(empty).toHaveCSS('background-color', 'rgb(223, 233, 251)')
  await page.keyboard.press('ArrowRight')
  await checkActive('')
  await page.keyboard.press('ArrowRight')
  await expect(active).toHaveCount(0)
  expect(await selection(page)).toMatchObject({ headText: 'After table', unchanged: true, history: 0 })
})

test('arrows move between lines of a cell before crossing to the same column', async ({ page }) => {
  await mount(page, 'arrows')
  await page.addStyleTag({ content: '.reader-table { width: 18rem } .reader-table table { table-layout: fixed; width: 100%; font-family: monospace }' })
  await selectText(page, 'abc\ndef', 1)
  for (const [key, headText, headOffset] of [
    ['ArrowDown', 'abc\ndef', 5], ['ArrowDown', 'Cell C', 1],
    ['ArrowUp', 'abc\ndef', 5], ['ArrowUp', 'abc\ndef', 1],
    ['ArrowLeft', 'abc\ndef', 0], ['ArrowRight', 'abc\ndef', 1],
  ] as const) {
    await page.keyboard.press(key)
    await expect.poll(() => selection(page)).toMatchObject({ headText, headOffset, empty: true, unchanged: true, history: 0 })
  }
  const wrapped = (await editor(page).locator('tr').nth(1).locator('td').last().textContent())!
  await selectText(page, wrapped, 1)
  await page.keyboard.press('ArrowDown')
  await expect.poll(async () => (await selection(page)).headOffset).toBeGreaterThan(1)
  expect(await selection(page)).toMatchObject({ headText: wrapped, empty: true, unchanged: true, history: 0 })
  await page.keyboard.press('ArrowUp')
  await expect.poll(() => selection(page)).toMatchObject({ headText: wrapped, headOffset: 1 })
})

test('arrows wrap across rows in cell order and leave a nested table only at its edges', async ({ page }) => {
  await mount(page, 'arrows')
  for (const [start, offset, key, headText, headOffset] of [
    ['Header B', 8, 'ArrowRight', 'abc\ndef', 0], ['abc\ndef', 0, 'ArrowLeft', 'Header B', 8],
    ['Header A', 0, 'ArrowLeft', 'Before table', 12], ['Header A', 2, 'ArrowUp', 'Before table', 12],
    ['', 0, 'ArrowRight', 'After table', 0], ['', 0, 'ArrowDown', 'After table', 0],
  ] as const) {
    await selectText(page, start, offset)
    await page.keyboard.press(key)
    await expect.poll(() => selection(page)).toMatchObject({ headText, headOffset, empty: true, unchanged: true, history: 0 })
  }
})

test('arrows visit merged cells once, collapse a cell range, and stop at the next leaf block', async ({ page }) => {
  await mount(page, 'prose')
  await selectText(page, 'Cell E', 6)
  await page.keyboard.press('ArrowRight')
  expect(await selection(page)).toMatchObject({ headText: 'Cell F', headOffset: 0, unchanged: true })
  await page.keyboard.press('ArrowLeft')
  expect(await selection(page)).toMatchObject({ headText: 'Cell E', headOffset: 6, unchanged: true })
  await page.keyboard.press('Shift+ArrowDown')
  expect(await selection(page)).toMatchObject({ type: 'ssdf-table-range', headText: 'Cell F' })
  await page.keyboard.press('ArrowDown')
  expect(await selection(page)).toMatchObject({ type: 'text', headText: 'Cell F', headOffset: 0, empty: true })
  await selectText(page, 'Cell C', 1)
  await page.keyboard.press('ArrowDown')
  await expect(editor(page).locator('hr').first()).toHaveClass(/ProseMirror-selectednode/)
  expect(await selection(page)).toMatchObject({ type: 'node', unchanged: true, history: 0 })
})

for (const [tag, label] of [['ul', 'Bullet'], ['ol', 'Number']]) {
  test(`Tab changes one level in the ${label.toLowerCase()} list and keeps the caret`, async ({ page }) => {
    await mount(page, 'lists')
    const second = `${label} second`
    await selectText(page, second, 2)
    await page.keyboard.press('Tab')
    await expect(editor(page)).toBeFocused()
    await expect(editor(page).locator(`${tag} ${tag} > li > p`)).toHaveText(second)
    expect(await selection(page)).toMatchObject({ headText: second, headOffset: 2, empty: true })
    await page.keyboard.press('Shift+Tab')
    await expect(editor(page)).toBeFocused()
    await expect(editor(page).locator(`${tag} ${tag}`)).toHaveCount(0)
    await expect(editor(page).locator(`${tag} > li > p`)).toHaveText([`${label} first`, second])
    expect(await selection(page)).toMatchObject({ headText: second, headOffset: 2, empty: true })
  })
}

test('Tab keeps the first list item in place when it cannot be nested', async ({ page }) => {
  await mount(page, 'lists')
  await selectText(page, 'Bullet first', 2)
  await tab(page, 'Tab', 'Bullet first', 2)
})

test('arrows cross list levels and Shift+Enter breaks only the current item', async ({ page }) => {
  await mount(page, 'nested')
  await selectText(page, 'Parent', 2)
  for (const [key, headText, headOffset] of [
    ['End', 'Parent', 6], ['ArrowRight', 'Alpha', 0], ['ArrowDown', 'Beta', 0],
    ['ArrowUp', 'Alpha', 0], ['ArrowLeft', 'Parent', 6], ['Home', 'Parent', 0], ['ArrowRight', 'Parent', 1],
  ] as const) {
    await page.keyboard.press(key)
    await expect.poll(() => selection(page)).toMatchObject({ headText, headOffset, empty: true, unchanged: true })
  }
  await page.keyboard.press('Shift+Enter')
  await expect(editor(page).locator('ul > li > p br')).toHaveCount(1)
  expect(await selection(page)).toMatchObject({ headText: 'P\narent', headOffset: 2, empty: true })
  await page.keyboard.press('Control+z')
  expect(await selection(page)).toMatchObject({ headText: 'Parent', headOffset: 1, unchanged: true })
})

test('Enter keeps children on the parent and Delete joins the new sibling to the next one', async ({ page }) => {
  await mount(page, 'nested')
  await selectText(page, 'Parent')
  await page.keyboard.press('End')
  await page.keyboard.press('Enter')
  expect(await selection(page)).toMatchObject({ headText: '', headOffset: 0, empty: true })
  await page.keyboard.press('x')
  const items = editor(page).locator('ul > li > p')
  await expect(items).toHaveText(['Parent', 'x', 'Tail'])
  await expect(editor(page).locator('ul > li:first-child > ol > li > p')).toHaveText(['Alpha', 'Beta'])
  await page.keyboard.press('Delete')
  await expect(items).toHaveText(['Parent', 'xTail'])
  expect(await selection(page)).toMatchObject({ headText: 'xTail', headOffset: 1, empty: true })
})

test('Backspace promotes children of the first empty item and Undo restores the empty parent', async ({ page }) => {
  await mount(page, 'nested')
  await selectText(page, 'Parent')
  await page.keyboard.press('Shift+End')
  await page.keyboard.press('Backspace')
  const children = editor(page).locator('ul > li:first-child > ol > li > p')
  await expect(children).toHaveText(['Alpha', 'Beta'])
  const blank = await selection(page)
  expect(blank).toMatchObject({ headText: '', headOffset: 0, empty: true })
  await page.keyboard.press('Backspace')
  await expect(editor(page).locator('section > ol > li > p')).toHaveText(['Alpha', 'Beta'])
  await expect(editor(page).locator('section > ul > li > p')).toHaveText(['Tail'])
  const promoted = await selection(page)
  await page.keyboard.press('Control+z')
  await expect(children).toHaveText(['Alpha', 'Beta'])
  expect(await selection(page)).toEqual(blank)
  expect(promoted).toMatchObject({ headText: 'Alpha', headOffset: 0, empty: true })
})

test('table navigation takes priority inside a list even at a table edge', async ({ page }) => {
  await mount(page, 'lists')
  await expect(editor(page).locator('ol li table')).toHaveCount(1)
  await selectText(page, 'Header B')
  await tab(page, 'Tab', 'Cell C')
  await tab(page, 'Shift+Tab', 'Header B')
  await tab(page, 'Shift+Tab', 'Header A')
  await tab(page, 'Shift+Tab', 'Header A')
  await selectText(page, 'Cell F', 1)
  await tab(page, 'Tab', 'Cell F', 1)
  await page.keyboard.press('ArrowDown')
  expect(await selection(page)).toMatchObject({ headText: 'Cell F', headOffset: 1, unchanged: true })
  await selectText(page, 'Header A', 1)
  await page.keyboard.press('ArrowUp')
  expect(await selection(page)).toMatchObject({ headText: 'Number second', headOffset: 13, unchanged: true, history: 0 })
  await expect(editor(page).locator('ol ol')).toHaveCount(0)
})

for (const direction of ['Tab', 'Shift+Tab'] as const) {
  test(`Escape followed by ${direction} leaves the table and preserves the selection`, async ({ page }) => {
    await page.clock.install({ time: new Date('2026-01-01T00:00:00Z') })
    await mount(page, 'table')
    await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'))
    await selectText(page, 'Cell D', 2)
    const before = await selection(page)
    await page.keyboard.press('Escape')
    await expect(editor(page)).toBeFocused()
    await page.clock.runFor(1900)
    await page.keyboard.press(direction)
    await expect(direction === 'Tab' ? next(page) : previous(page)).toBeFocused()
    expect(await selection(page)).toEqual(before)
  })
}

test('typing and moving focus cancel the Escape shortcut', async ({ page }) => {
  await mount(page, 'prose')
  await selectText(page, 'Body paragraph', 2)
  await page.keyboard.press('Escape')
  await page.keyboard.press('x')
  await expect(editor(page).getByText('Boxdy paragraph')).toBeVisible()
  const edited = await selection(page)
  expect(edited).toMatchObject({ headText: 'Boxdy paragraph', headOffset: 3, empty: true })
  await page.keyboard.press('Tab')
  await expect(editor(page)).toBeFocused()
  expect(await selection(page)).toEqual(edited)
  await page.keyboard.press('Escape')
  await next(page).focus()
  await editor(page).focus()
  await page.keyboard.press('Shift+Tab')
  await expect(editor(page)).toBeFocused()
  expect(await selection(page)).toEqual(edited)
})

test('the Escape shortcut expires after two seconds', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-01-01T00:00:00Z') })
  await mount(page, 'table')
  await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'))
  await selectText(page, 'Cell D', 2)
  await page.keyboard.press('Escape')
  await page.clock.runFor(2001)
  await tab(page, 'Tab', 'Cell E')
})

test('Escape that closes the editing menu leaves Tab in the table', async ({ page }) => {
  await mount(page, 'table')
  await selectText(page, 'Cell D', 2)
  await page.keyboard.press('Shift+F10')
  const menu = page.getByRole('menu', { name: '本文の編集メニュー' })
  await expect(menu).toBeVisible()
  await expect(editor(page).locator('.table-cell-active')).toHaveText('Cell D')
  await page.keyboard.press('Escape')
  await expect(menu).toHaveCount(0)
  await expect(editor(page)).toBeFocused()
  await tab(page, 'Tab', 'Cell E')
})

test('Tab and Escape do not act as editor commands during IME input', async ({ page }) => {
  await mount(page, 'table')
  await selectText(page, 'Cell D', 2)
  const before = await selection(page)
  // Synthetic key flags isolate the editor guard from the browser's native IME and focus behavior.
  await editor(page).evaluate(element => {
    for (const flags of [{ isComposing: true }, { keyCode: 229 }]) {
      for (const key of ['Tab', 'Escape']) {
        element.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...flags }))
      }
    }
  })
  expect(await selection(page)).toEqual(before)
  await tab(page, 'Tab', 'Cell E')
})
