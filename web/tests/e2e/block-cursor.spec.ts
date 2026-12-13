import { expect, test, type Locator, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type { cursor } from './fixtures/block-cursor.ts'

let server: ViteDevServer
test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false,
    server: { host: '127.0.0.1', port: 0, hmr: false }, appType: 'custom', logLevel: 'error',
  })
  await server.listen()
})
test.afterAll(async () => { await server?.close() })

async function fixture(page: Page, example: string) {
  await page.route('**/fixture.html*', route => route.fulfill({ contentType: 'text/html', body: `<!doctype html>
    <meta charset="utf-8"><style>:root { --measure: 38rem; --border: gray; --accent: green }</style>
    <div class="document-editor" style="height:450px"><div class="richtext-stage"></div></div>
    <script type="module" src="/tests/e2e/fixtures/block-cursor.ts"></script>` }))
  await page.goto(server.resolvedUrls!.local[0] + 'fixture.html?' + example)
  await expect(page.locator('h1')).toHaveText('Title')
}

const read = (page: Page): Promise<ReturnType<typeof cursor>> => page.evaluate(() => window.cursor())
async function outside(block: Locator, side: 'right' | 'below' = 'below') {
  await block.evaluate(el => el.scrollIntoView({ block: 'center' }))
  const { x, y, width, height } = (await block.boundingBox())!
  const mouse = block.page().mouse
  if (side === 'right') await mouse.click(x + width + 4, y + height / 2)
  else await mouse.click(x + 20, y + height + 3)
}

test('right and lower margins of consecutive empty and filled blocks target exactly that block after scrolling', async ({ page }) => {
  await fixture(page, 'blocks')
  const blocks = page.locator('.richtext-body > section > :not(h1, .ProseMirror-widget)')
  const types = ['code_block', 'code_block', 'table', 'table', 'quote', 'quote',
    'bullet_list', 'bullet_list', 'ordered_list', 'ordered_list', 'horizontal_rule']
  for (const [index, before] of types.entries()) {
    for (const side of ['right', 'below'] as const) {
      await outside(blocks.nth(index), side)
      expect(await read(page), before + ' ' + side).toMatchObject({
        type: 'gapcursor', before, index: index + 2, unchanged: true, history: 0,
      })
      await expect(page.locator('.richtext-body')).toBeFocused()
      await expect(page.locator('.ProseMirror-focused .ProseMirror-gapcursor')).toHaveCount(1)
    }
  }
})

test('nested gaps stay in their context, but the outside of a quote uses its following paragraph', async ({ page }) => {
  await fixture(page, 'nested')
  await outside(page.locator('.sousarc-code').first(), 'right')
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'quote', before: 'code_block' })
  await outside(page.locator('.reader-table'))
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'quote', before: 'table' })
  await outside(page.locator('hr'))
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'list_item', before: 'horizontal_rule' })
  await outside(page.locator('.sousarc-code').last(), 'right')
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'list_item', before: 'code_block' })
  await outside(page.locator('blockquote'))
  expect(await read(page)).toMatchObject({ type: 'text', parent: 'paragraph', offset: 0, unchanged: true, history: 0 })
  await page.keyboard.insertText('prefix ')
  await expect(page.locator('p')).toHaveText('prefix next')
})

test('line ends still select text and clicks below the final line stay in its section', async ({ page }) => {
  for (const [name, tag, before] of [['paragraph', 'p', 'paragraph'], ['heading', 'h2', 'heading'], ['title', 'h1', 'root_heading']]) {
    await fixture(page, name)
    const line = page.locator(tag)
    await line.click({ position: { x: 400, y: 12 } })
    expect(await read(page)).toMatchObject({ type: 'text', parent: before, offset: (await line.innerText()).length })
    await page.mouse.click(320, 390)
    expect(await read(page)).toMatchObject({ type: 'gapcursor', before, unchanged: true, history: 0 })
    await page.keyboard.press('Enter')
    await expect(page.locator(tag + ' + p')).toHaveCount(1)
  }
})

test('typing, paste and Enter each create just one paragraph, undo restores the gap', async ({ page }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
  for (const key of ['type', 'insertText', 'paste', 'Enter', 'beforeinput'] as const) {
    await fixture(page, 'input')
    await outside(page.locator('.sousarc-code').first())
    if (key === 'type') await page.keyboard.type('typed')
    if (key === 'insertText') await page.keyboard.insertText('入力')
    if (key === 'paste') {
      await page.evaluate(() => navigator.clipboard.writeText('pasted'))
      await page.keyboard.press('Control+v')
    }
    if (key === 'Enter') await page.keyboard.press('Enter')
    if (key === 'beforeinput') await page.locator('.richtext-body').evaluate(el => el.dispatchEvent(
      new InputEvent('beforeinput', { inputType: 'insertParagraph', bubbles: true, cancelable: true })))
    const expected = { type: 'typed', insertText: '入力', paste: 'pasted', Enter: '', beforeinput: '' }[key]
    await expect(page.locator('p'), key).toHaveText(expected)
    await expect(page.locator('.sousarc-code + p + .sousarc-code')).toHaveCount(1)
    expect(await read(page)).toMatchObject({ parent: 'paragraph', history: 1 })
    await page.keyboard.press('Control+z')
    expect(await read(page)).toMatchObject({ type: 'gapcursor', unchanged: true, history: 0 })
  }
})

test('real composition at a gap stays in a new paragraph', async ({ page }) => {
  await fixture(page, 'input')
  await outside(page.locator('.sousarc-code').first())
  const ime = await page.context().newCDPSession(page)
  try {
    await ime.send('Input.imeSetComposition', { text: 'もり', selectionStart: 2, selectionEnd: 2 })
    await expect(page.locator('p')).toHaveText('もり')
    await ime.send('Input.insertText', { text: '森' })
    await expect(page.locator('p')).toHaveText('森')
    await expect(page.locator('.cm-line')).toHaveText(['left', 'right'])
  } finally { await ime.detach() }
})

test('inside clicks and dragging text into the margin retain native selections', async ({ page }) => {
  await fixture(page, 'blocks')
  await page.locator('.cm-content').last().click()
  await expect(page.locator('.cm-content').last()).toBeFocused()
  for (const selector of ['td', 'blockquote p', 'ul p', 'ol p']) {
    await page.locator(selector).click()
    expect(await read(page), selector).toMatchObject({ type: 'text', parent: selector === 'td' ? 'table_cell' : 'paragraph' })
  }
  const line = page.locator('ol p')
  const { x, y, width, height } = (await line.boundingBox())!
  await page.mouse.move(x + 1, y + height / 2)
  await page.mouse.down()
  await page.mouse.move(x + width + 4, y + height / 2, { steps: 6 })
  await page.mouse.up()
  expect(await read(page)).toMatchObject({ type: 'text', empty: false, unchanged: true, history: 0 })
  await page.locator('hr').click()
  expect(await read(page)).toMatchObject({ type: 'node', unchanged: true, history: 0 })
})

test('ordinary text arrows enter and leave CodeMirror, and arrows from a gap move into the adjacent code', async ({ page }) => {
  await fixture(page, 'prose')
  await page.locator('p').first().click()
  await page.keyboard.press('End')
  await page.keyboard.press('ArrowRight')
  await expect.poll(() => read(page)).toMatchObject({ type: 'text', parent: 'paragraph', offset: 0, unchanged: true, history: 0 })
  await page.keyboard.press('ArrowLeft')
  await expect.poll(() => read(page)).toMatchObject({ type: 'text', parent: 'paragraph', offset: 3, unchanged: true, history: 0 })
  await fixture(page, 'arrows')
  const code = page.locator('.cm-content')
  await page.locator('p').first().click()
  await page.keyboard.press('End')
  await page.keyboard.press('ArrowRight')
  await expect(code).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  expect(await read(page)).toMatchObject({ parent: 'paragraph', offset: 5, history: 0 })
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Control+End')
  await page.keyboard.press('ArrowRight')
  expect(await read(page)).toMatchObject({ parent: 'paragraph', offset: 0, unchanged: true, history: 0 })
  await fixture(page, 'input')
  for (const [key, index] of [['ArrowLeft', 0], ['ArrowRight', 1]] as const) {
    await outside(page.locator('.sousarc-code').first())
    await page.keyboard.press(key)
    await expect(page.locator('.cm-content').nth(index)).toBeFocused()
    expect(await read(page)).toMatchObject({ parent: 'code_block', unchanged: true, history: 0 })
  }
})
