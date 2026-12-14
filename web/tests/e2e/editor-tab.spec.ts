import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type {} from './fixtures/editor-tab.tsx'

let server: ViteDevServer
let origin: string

test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false,
    server: { host: '127.0.0.1', port: 0 }, appType: 'custom', logLevel: 'error',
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

async function mount(page: Page, example: 'prose' | 'table' | 'lists' | 'nested') {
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
