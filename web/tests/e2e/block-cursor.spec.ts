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
const caret = (text: string, offset = text.length) => ({ type: 'text', parent: 'paragraph', empty: true, text, offset })

async function marginPoint(block: Locator, side: 'right' | 'below' = 'below') {
  await block.evaluate(el => el.scrollIntoView({ block: 'center' }))
  const { x, y, width, height } = (await block.boundingBox())!
  return side === 'right' ? { x: x + width + 4, y: y + height / 2 } : { x: x + 20, y: y + height + 3 }
}

async function outside(block: Locator, side: 'right' | 'below' = 'below') {
  const { x, y } = await marginPoint(block, side)
  await block.page().mouse.click(x, y)
}

test('right and lower margins of consecutive empty and filled blocks target exactly that block after scrolling', async ({ page }) => {
  await fixture(page, 'blocks')
  const blocks = page.locator('.richtext-body > section > :not(h1, .ProseMirror-widget)')
  const types = ['code_block', 'code_block', 'table', 'table', 'quote', 'quote', 'horizontal_rule']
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

test('right and lower margins follow the displayed boxes when they are reordered', async ({ page }) => {
  await fixture(page, 'input')
  await page.addStyleTag({ content: `
    .richtext-body > section { display: flex; flex-direction: column }
    .reader-heading + .sousarc-code { order: 1; margin-inline-end: 2rem }
  ` })
  const code = page.locator('.sousarc-code')
  expect((await code.nth(1).boundingBox())!.y).toBeLessThan((await code.nth(0).boundingBox())!.y)
  for (const side of ['right', 'below'] as const) {
    for (const index of [0, 1]) {
      await outside(code.nth(index), side)
      expect(await read(page)).toMatchObject({ type: 'gapcursor', before: 'code_block', index: index + 2, unchanged: true, history: 0 })
    }
  }
})

test('the lower margin belongs to the block above the pointer when two blocks share a row', async ({ page }) => {
  await fixture(page, 'input')
  await page.addStyleTag({ content: `
    .richtext-body > section { display: grid; grid-template-columns: 1fr 1fr; column-gap: 18px }
    .richtext-body h1 { grid-column: 1 / -1 }
    .sousarc-code { min-width: 0 }
    .ProseMirror-widget { position: absolute }
  ` })
  const code = page.locator('.sousarc-code')
  for (const index of [1, 0]) {
    await outside(code.nth(index), 'below')
    expect(await read(page)).toMatchObject({ type: 'gapcursor', index: index + 2, unchanged: true, history: 0 })
  }
  // The point below the shorter block is still beside the taller one.
  for (const index of [1, 0]) {
    const style = await page.addStyleTag({ content: `
      .sousarc-code { align-self: start }
      .sousarc-code:nth-of-type(${2 - index}) { padding-bottom: 48px }
    ` })
    expect((await code.nth(index).boundingBox())!.height).toBeLessThan((await code.nth(1 - index).boundingBox())!.height)
    await outside(code.nth(index), 'below')
    expect(await read(page)).toMatchObject({ type: 'gapcursor', index: index + 2, unchanged: true, history: 0 })
    await style.evaluate(style => { style.parentNode?.removeChild(style) })
  }
})

test('margins of empty and code-only lists without a sibling paragraph preserve the exact text range', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', error => errors.push(error.message))
  for (const [name, ...selectors] of [['blocks', 'ul:empty', 'ol:empty'], ['nested', 'ul']]) {
    await fixture(page, name)
    await page.locator('h1').click()
    await page.keyboard.press('Shift+ArrowLeft')
    await expect.poll(() => read(page)).toMatchObject({ type: 'text', empty: false, unchanged: true, history: 0 })
    const range = await read(page)
    for (const selector of selectors) {
      for (const side of ['right', 'below'] as const) {
        await outside(page.locator(selector), side)
        expect(await read(page), selector + ' ' + side).toEqual(range)
      }
    }
  }
  expect(errors).toEqual([])
})

test('right and lower margins of filled lists place the caret at their own paragraph end', async ({ page }) => {
  await fixture(page, 'blocks')
  for (const side of ['right', 'below'] as const) {
    for (const [tag, text] of [['ul', 'bullet'], ['ol', 'ordered']]) {
      await outside(page.locator(tag).last(), side)
      expect(await read(page), tag + ' ' + side).toMatchObject({ ...caret(text), unchanged: true, history: 0 })
      await expect(page.locator('.richtext-body')).toBeFocused()
      await expect(page.locator('.ProseMirror-gapcursor')).toHaveCount(0)
    }
  }
})

test('list margins skip trailing code and table items and prefer nested text over the next paragraph', async ({ page }) => {
  await fixture(page, 'mixed')
  await outside(page.locator('ol'), 'right')
  expect(await read(page)).toMatchObject({ ...caret('last'), unchanged: true, history: 0 })
  await page.locator('section > p').click()
  await outside(page.locator('ul'))
  const end = await read(page)
  expect(end).toMatchObject({ ...caret('last'), unchanged: true, history: 0 })
  await page.keyboard.insertText('!')
  await expect(page.locator('p, td')).toHaveText(['first', 'middle', 'last!', 'cell', 'next'])
  expect(await read(page)).toMatchObject({ ...caret('last!'), history: 1 })
  await page.keyboard.press('Control+z')
  expect(await read(page)).toEqual(end)
  await page.keyboard.press('Control+Shift+z')
  expect(await read(page)).toMatchObject({ ...caret('last!'), history: 1 })
})

test('Delete before a list enters its first body paragraph, then deletes one character', async ({ page }) => {
  await fixture(page, 'mixed')
  await outside(page.locator('hr'))
  expect(await read(page)).toMatchObject({ type: 'gapcursor', before: 'horizontal_rule' })
  await page.keyboard.press('Delete')
  expect(await read(page)).toMatchObject({ ...caret('first', 0), unchanged: true, history: 0 })
  await page.keyboard.press('Delete')
  await expect(page.locator('p, td')).toHaveText(['irst', 'middle', 'last', 'cell', 'next'])
  expect(await read(page)).toMatchObject({ ...caret('irst', 0), history: 1 })
})

test('a list without body paragraphs uses its next paragraph only on an outside click', async ({ page }) => {
  await fixture(page, 'nested')
  await outside(page.locator('ol'))
  expect(await read(page)).toMatchObject({ ...caret('inside', 0), unchanged: true, history: 0 })
  await outside(page.locator('.reader-table'))
  const gap = await read(page)
  expect(gap).toMatchObject({ type: 'gapcursor', before: 'table', unchanged: true, history: 0 })
  await page.keyboard.press('Delete')
  expect(await read(page)).toEqual(gap)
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
  await expect(page.locator('p, td')).toHaveText(['cell', 'inside', 'prefix next'])
})

test('line ends still select text and clicks below the final line stay in its section', async ({ page }) => {
  for (const [name, tag, before] of [['paragraph', 'p', 'paragraph'], ['heading', 'h2', 'heading'], ['title', 'h1', 'root_heading']]) {
    await fixture(page, name)
    const line = page.locator(tag)
    await line.click({ position: { x: 400, y: 12 } })
    expect(await read(page)).toMatchObject({ type: 'text', parent: before, offset: (await line.innerText()).length })
    await page.keyboard.press('ArrowLeft')
    await page.mouse.click(320, 390)
    const target = name === 'paragraph' ? caret('last') : { type: 'gapcursor', before }
    expect(await read(page)).toMatchObject({ ...target, unchanged: true, history: 0 })
    await page.keyboard.press('Enter')
    await expect(page.locator(tag + ' + p')).toHaveCount(1)
  }
})

test('repeated Backspace from paragraph and list margins deletes only text, never selecting the block', async ({ page }) => {
  for (const [name, tag, text] of [['paragraph', 'p', 'last'], ['blocks', 'ul', 'bullet'], ['blocks', 'ol', 'ordered']]) {
    await fixture(page, name)
    await outside(page.locator(tag).last())
    expect(await read(page)).toMatchObject(caret(text))
    for (let offset = text.length - 1; offset >= 0; offset--) {
      await page.keyboard.press('Backspace')
      await expect.poll(() => read(page)).toMatchObject(caret(text.slice(0, offset)))
    }
    await expect(page.locator(tag === 'p' ? 'section > p' : tag + ' > li > p')).toHaveText('')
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
    await expect(page.locator('.richtext-body')).toBeFocused()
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

test('a drag from either margin stays cancelled after returning to the press point', async ({ page }) => {
  await fixture(page, 'arrows')
  const code = page.locator('.sousarc-code')
  for (const side of ['right', 'below'] as const) {
    await page.locator('p').first().click()
    await page.keyboard.press('End')
    await page.keyboard.press('Shift+ArrowLeft')
    await expect.poll(() => read(page)).toMatchObject({ text: 'start', empty: false, unchanged: true, history: 0 })
    const range = await read(page)
    const { x, y } = await marginPoint(code, side)
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + 12, y)
    await page.mouse.move(x, y)
    await page.mouse.up()
    expect(await read(page), side).toEqual(range)

    await page.mouse.down()
    await page.mouse.move(x + 4, y)
    await page.mouse.up()
    expect(await read(page), side).toMatchObject({ ...caret('end', 0), unchanged: true, history: 0 })
  }
})

test('Escape, pointer cancellation, blur and a new table press clear a pending margin click', async ({ page }) => {
  await fixture(page, 'blocks')
  const code = page.locator('.sousarc-code').first()
  const cell = page.locator('td')
  for (const reason of ['Escape', 'pointercancel', 'blur', 'table press']) {
    await page.locator('h1').click()
    const before = await read(page)
    const { x, y } = await marginPoint(code, 'right')
    if (reason === 'pointercancel') {
      await page.evaluate(() => {
        document.addEventListener('pointerup', ({ pointerId }) => {
          document.dispatchEvent(new PointerEvent('pointercancel', { pointerId }))
        }, { capture: true, once: true })
      })
    }
    await page.mouse.move(x, y)
    await page.mouse.down()
    if (reason === 'Escape') await page.keyboard.press('Escape')
    if (reason === 'blur') await page.locator('.richtext-body').evaluate(el => (el as HTMLElement).blur())
    if (reason === 'table press') {
      await cell.evaluate(el => {
        el.addEventListener('pointerdown', event => event.preventDefault(), { once: true })
        el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, buttons: 1 }))
      })
    }
    await page.mouse.up()
    expect(await read(page), reason).toEqual(before)
    await outside(code, 'right')
    expect(await read(page), reason).toMatchObject({ type: 'gapcursor', before: 'code_block', unchanged: true, history: 0 })
  }
})

test('editing the document during a margin press cancels its pending caret move', async ({ page }) => {
  await fixture(page, 'arrows')
  await page.locator('p').first().click()
  await page.keyboard.press('End')
  const { x, y } = await marginPoint(page.locator('.sousarc-code'), 'right')
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.keyboard.insertText('!')
  await expect(page.locator('p').first()).toHaveText('start!')
  await page.mouse.up()
  expect(await read(page)).toMatchObject({ ...caret('start!'), history: 1 })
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

test('frame margins allow typing outside the last frame and keep nested gaps inside', async ({ page }) => {
  await fixture(page, 'frames')
  await outside(page.locator('.reader-box .sousarc-code'))
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'box', before: 'code_block' })
  await outside(page.locator('.reader-box'), 'right')
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'root_section', before: 'box' })
  await outside(page.locator('.reader-collapse'))
  expect(await read(page)).toMatchObject({ type: 'gapcursor', parent: 'root_section', before: 'collapse', history: 0 })
  await page.keyboard.insertText('outside')
  await expect(page.locator('.reader-collapse + p')).toHaveText('outside')
})
