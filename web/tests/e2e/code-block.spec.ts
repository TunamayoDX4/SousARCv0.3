import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type {} from './fixtures/code-block.ts'

let server: ViteDevServer
let origin: string

test.beforeAll(async () => {
  server = await createServer({ root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false,
    server: { host: '127.0.0.1', port: 0 }, appType: 'custom', logLevel: 'silent' })
  await server.listen()
  origin = server.resolvedUrls!.local[0]
})
test.afterAll(async () => { await server?.close() })

const code = (page: Page) => page.getByRole('textbox', { name: 'コードブロックの本文' })
const language = (page: Page) => page.getByRole('combobox', { name: 'コードブロックの言語' })
const selectCode = (page: Page, anchor: number, head = anchor) =>
  page.evaluate(({ anchor, head }) => window.codeBlockFixture.select(anchor, head), { anchor, head })
const codeSelection = (page: Page) => page.evaluate(() => window.codeBlockFixture.selection())
const readDocument = (page: Page) => page.evaluate(() => window.codeBlockFixture.document())

async function mount(page: Page, source: string | string[], width?: number) {
  const blocks = typeof source === 'string' ? [source] : source
  const params = new URLSearchParams({ blocks: JSON.stringify(blocks) })
  if (width !== undefined) params.set('width', String(width))
  await page.route('**/code-fixture.html?*', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><div id="editor"></div><button>Outside</button>' +
      '<script type="module" src="/tests/e2e/fixtures/code-block.ts"></script>' }))
  await page.goto(`${origin}code-fixture.html?${params}`)
  await expect(code(page)).toHaveCount(blocks.length)
}

test('vertical arrows traverse wrapped rows before leaving the code block', async ({ page }) => {
  const source = 'abcdefghij '.repeat(6).trimEnd()
  await mount(page, source)
  const initial = await readDocument(page)
  const editor = code(page)
  await editor.evaluate(element => { element.closest<HTMLElement>('.sousarc-code')!.style.width = '220px' })
  const rows = await editor.locator('.cm-line').evaluate(line => {
    const range = document.createRange()
    range.selectNodeContents(line)
    return new Set(Array.from(range.getClientRects(), rect => rect.top)).size
  })
  expect(rows).toBeGreaterThan(2)

  for (const { key, start, direction, destination } of [
    { key: 'ArrowDown', start: 2, direction: 1, destination: 'After' },
    { key: 'ArrowUp', start: source.length - 2, direction: -1, destination: 'Before' },
  ]) {
    await selectCode(page, start)
    let previous = start
    for (let row = 1; row < rows; row++) {
      await page.keyboard.press(key)
      await expect(editor).toBeFocused()
      const [anchor, head] = await codeSelection(page)
      expect(head).toBe(anchor)
      expect(direction * (head - previous)).toBeGreaterThan(0)
      previous = head
    }
    await page.keyboard.press(key)
    await expect(page.locator('.ProseMirror')).toBeFocused()
    const paragraph = page.getByText(destination, { exact: true })
    expect(await paragraph.evaluate(element => element.contains(window.getSelection()!.focusNode))).toBe(true)
  }
  expect(await readDocument(page)).toEqual(initial)
})

test('vertical arrows can leave a right-to-left code line', async ({ page }) => {
  await mount(page, 'אבגדהוזחטי')
  for (const key of ['ArrowUp', 'ArrowDown']) {
    await selectCode(page, 3)
    await page.keyboard.press(key)
    await expect(page.locator('.ProseMirror')).toBeFocused()
  }
})

test('Tab indents the current code line at its start and Shift+Tab restores it', async ({ page }) => {
  await mount(page, 'alpha\nbravo')
  const initial = await readDocument(page)
  await selectCode(page, 8)
  await page.keyboard.press('Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([12, 12])
  expect(await readDocument(page)).toEqual(initial.with(2, ['code_block', 'alpha\n    bravo']))
  await page.keyboard.press('Shift+Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([8, 8])
  expect(await readDocument(page)).toEqual(initial)
  await page.keyboard.press('Shift+Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([8, 8])
  expect(await readDocument(page)).toEqual(initial)
})

test('Tab indents a backward multiline code selection as one undoable edit', async ({ page }) => {
  await mount(page, 'one\n  two\nthree')
  const initial = await readDocument(page)
  await selectCode(page, 10, 1)
  await page.keyboard.press('Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([18, 5])
  const indented = initial.with(2, ['code_block', '    one\n      two\nthree'])
  expect(await readDocument(page)).toEqual(indented)
  await page.keyboard.press('Control+z')
  await expect(code(page)).toBeFocused()
  expect(await readDocument(page)).toEqual(initial)
  expect(await codeSelection(page)).toEqual([10, 1])
  await page.keyboard.press('Control+Shift+z')
  await expect(code(page)).toBeFocused()
  expect(await readDocument(page)).toEqual(indented)
  await selectCode(page, 18, 5)
  await page.keyboard.press('Shift+Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([10, 1])
  expect(await readDocument(page)).toEqual(initial)
})

test('Escape lets Tab and Shift+Tab reach the controls next to code', async ({ page }) => {
  await mount(page, 'alpha')
  const initial = await readDocument(page)
  await selectCode(page, 2)
  await page.keyboard.press('Escape')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Outside' })).toBeFocused()
  await selectCode(page, 4, 2)
  await page.keyboard.press('Escape')
  await page.keyboard.press('Shift+Tab')
  await expect(language(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([4, 2])
  expect(await readDocument(page)).toEqual(initial)
})

test('typing cancels the Escape shortcut in code', async ({ page }) => {
  await mount(page, 'alpha')
  await selectCode(page, 2)
  await page.keyboard.press('Escape')
  await page.keyboard.press('x')
  await page.keyboard.press('Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([7, 7])
  expect((await readDocument(page))[2]).toEqual(['code_block', '    alxpha'])
})

test('moving focus and expiration cancel the Escape shortcut in code', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-01-01T00:00:00Z') })
  await mount(page, 'alpha')
  await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'))
  await selectCode(page, 2)
  await page.keyboard.press('Escape')
  await language(page).focus()
  await selectCode(page, 2)
  await page.keyboard.press('Tab')
  await expect(code(page)).toBeFocused()
  expect((await readDocument(page))[2]).toEqual(['code_block', '    alpha'])
  await page.keyboard.press('Escape')
  await page.clock.runFor(2001)
  await page.keyboard.press('Shift+Tab')
  await expect(code(page)).toBeFocused()
  expect(await codeSelection(page)).toEqual([2, 2])
  expect((await readDocument(page))[2]).toEqual(['code_block', 'alpha'])
})

test('a composing Tab leaves the code text unchanged', async ({ page }) => {
  await mount(page, 'alpha')
  await selectCode(page, 2)
  const ime = await page.context().newCDPSession(page)
  try {
    await ime.send('Input.imeSetComposition', { text: 'もり', selectionStart: 2, selectionEnd: 2 })
    await expect(code(page)).toHaveText('alもりpha')
    // Deliver a composing key without asking Chromium to emulate the IME candidate window.
    await code(page).evaluate(element => element.dispatchEvent(new KeyboardEvent('keydown', {
      key: 'Tab', bubbles: true, cancelable: true, isComposing: true,
    })))
    await expect(code(page)).toBeFocused()
    await ime.send('Input.insertText', { text: '森' })
    await expect.poll(async () => (await readDocument(page))[2]).toEqual(['code_block', 'al森pha'])
  } finally { await ime.detach() }
})

test('the language selector keeps native Tab traversal and can change the language', async ({ page }) => {
  await mount(page, 'alpha')
  const initial = await readDocument(page)
  await language(page).focus()
  await page.keyboard.press('Shift+Tab')
  await expect(page.locator('.ProseMirror')).toBeFocused()
  await language(page).focus()
  await page.keyboard.press('Tab')
  await expect(code(page)).toBeFocused()
  await language(page).selectOption('plaintext')
  expect(await page.evaluate(() => window.codeBlockFixture.language())).toBe('plaintext')
  await expect(code(page)).toBeFocused()
  expect(await readDocument(page)).toEqual(initial)
})

test('a two-space setting applies to indentation and to existing tabs in both views', async ({ page }) => {
  const source = '\talpha'
  await mount(page, source, 2)
  const reader = page.locator('article pre > code')
  await expect(reader).toHaveCSS('tab-size', '2')
  await expect(code(page)).toHaveCSS('tab-size', '2')
  expect(await reader.textContent()).toBe(source)
  await selectCode(page, 3)
  await page.keyboard.press('Tab')
  expect((await readDocument(page))[2]).toEqual(['code_block', '  ' + source])
})

test('Backspace deletes an empty block once and outer undo restores it', async ({ page }) => {
  await mount(page, ['', 'next'])
  const initial = await readDocument(page)
  await code(page).first().press('Backspace')
  await expect(code(page)).toHaveCount(1)
  await expect(page.locator('.ProseMirror')).toBeFocused()
  expect(await readDocument(page)).toEqual(initial.filter((_, index) => index !== 2))
  await page.keyboard.press('Control+z')
  expect(await readDocument(page)).toEqual(initial)
})

test('beforeinput deletes an empty block only when cancelable and outside IME', async ({ page }) => {
  await mount(page, '')
  await code(page).focus()
  const guarded = await code(page).evaluate(element => {
    function backspace(options: KeyboardEventInit) {
      return element.dispatchEvent(new KeyboardEvent('keydown', { key: 'Backspace', bubbles: true, cancelable: true, ...options }))
    }
    function beforeinput(options: InputEventInit) {
      return element.dispatchEvent(new InputEvent('beforeinput', { inputType: 'deleteContentBackward', bubbles: true, ...options }))
    }
    backspace({ keyCode: 229 })
    beforeinput({ cancelable: true })
    backspace({ isComposing: true })
    beforeinput({ cancelable: true, isComposing: true })
    element.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }))
    backspace({})
    element.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true }))
    const noncancelable = beforeinput({ cancelable: false })
    return { stillPresent: element.isConnected, noncancelable }
  })
  expect(guarded).toEqual({ stillPresent: true, noncancelable: true })
  expect(await code(page).evaluate(element => element.dispatchEvent(new InputEvent('beforeinput', {
    inputType: 'deleteContentBackward', cancelable: true, bubbles: true,
  })))).toBe(false)
  await expect(code(page)).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect(code(page)).toHaveCount(1)
})

test('spaces count as code and a paired beforeinput cannot delete the newly empty block', async ({ page }) => {
  await mount(page, ' ')
  await page.evaluate(() => window.codeBlockFixture.select(0))
  await page.keyboard.press('Backspace')
  expect((await readDocument(page))[2]).toEqual(['code_block', ' '])
  await page.evaluate(() => window.codeBlockFixture.select(1))
  await page.keyboard.down('Backspace')
  await code(page).evaluate(element => element.dispatchEvent(new InputEvent('beforeinput', {
    inputType: 'deleteContentBackward', cancelable: true, bubbles: true,
  })))
  await page.keyboard.up('Backspace')
  expect((await readDocument(page))[2]).toEqual(['code_block', ''])
  await page.keyboard.press('Backspace')
  await expect(code(page)).toHaveCount(0)
  await page.keyboard.press('Control+z')
  expect((await readDocument(page))[2]).toEqual(['code_block', ''])
  await page.keyboard.press('Control+z')
  expect((await readDocument(page))[2]).toEqual(['code_block', ' '])
})

test('code menu inspection preserves selection and focus until preparation', async ({ page }) => {
  await mount(page, '**alpha** bravo')
  await expect(code(page).locator('.tok-strong:not(.tok-meta)')).toBeVisible()
  const checks = await page.evaluate(() => {
    const fixture = window.codeBlockFixture
    fixture.select(7, 2)
    const inside = fixture.inspect('.tok-strong:not(.tok-meta)', 4)
    const keyboard = fixture.inspect('.cm-content', 12, true)
    const header = fixture.inspect('.code-language')
    const padding = fixture.inspect('.sousarc-code', 12)
    const select = fixture.inspect('.code-language select option')
    const outside = fixture.inspect('.cm-line', 12)
    const inspected = fixture.selection()
    const focusPreserved = document.activeElement === document.querySelector('.cm-content')
    fixture.prepare()
    const prepared = fixture.selection()
    fixture.select(15, 0)
    const leftPadding = fixture.inspect('.cm-content')
    const destroyed = fixture.destroy()
    return { inside, keyboard, header, padding, select, outside, inspected, focusPreserved, prepared, leftPadding, destroyed }
  })
  expect(checks.inside).toEqual({ pos: 16, trigger: true,
    items: [['copy', 'コピー', false], ['cut', '切り取り', false], ['paste', '貼り付け', false]] })
  expect(checks.keyboard).toEqual(checks.inside)
  expect(checks.outside).toEqual({ ...checks.inside,
    items: [['copy', 'コピー', true], ['cut', '切り取り', true], ['paste', '貼り付け', false]] })
  expect(checks.header).toEqual(checks.outside)
  expect(checks.padding).toEqual(checks.outside)
  expect(checks.leftPadding).toEqual(checks.outside)
  expect(checks.select).toBeNull()
  expect(checks.destroyed).toBeNull()
  expect(checks.inspected).toEqual([7, 2])
  expect(checks.focusPreserved).toBe(true)
  expect(checks.prepared).toEqual([12, 12])
})

test('code menu writes and reads plain text and leaves native shortcuts available', async ({ page }) => {
  await mount(page, 'abc def')
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin })
  const run = (id: string) => page.evaluate(id => {
    const fixture = window.codeBlockFixture
    fixture.inspect('.cm-content', undefined, true)
    fixture.prepare()
    fixture.run(id)
  }, id)
  await page.evaluate(() => window.codeBlockFixture.select(0, 3))
  await page.getByRole('button', { name: 'Outside' }).focus()
  await run('copy')
  await expect(code(page)).toBeFocused()
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('abc')
  await run('cut')
  await expect.poll(async () => (await readDocument(page))[2]).toEqual(['code_block', ' def'])
  await page.evaluate(() => navigator.clipboard.writeText('<b>x</b>\r\n\ty'))
  await run('paste')
  await expect.poll(async () => (await readDocument(page))[2]).toEqual(['code_block', '<b>x</b>\n\ty def'])
  await page.evaluate(() => navigator.clipboard.writeText('native'))
  await page.keyboard.press('Control+v')
  await expect.poll(async () => (await readDocument(page))[2]).toEqual(['code_block', '<b>x</b>\n\tynative def'])
})

test('failed cut preserves text and a pending paste expires on selection change', async ({ page }) => {
  await mount(page, 'abc')
  await page.evaluate(() => {
    const fixture = window.codeBlockFixture
    fixture.select(0, 3)
    let resolvePaste: (text: string) => void
    Object.defineProperty(navigator, 'clipboard', { value: {
      writeText: () => Promise.reject(new Error('denied')),
      readText: () => new Promise<string>(resolve => { resolvePaste = resolve }),
    } })
    fixture.inspect('.cm-content', undefined, true)
    fixture.prepare()
    fixture.run('cut')
    window.addEventListener('late-paste', () => resolvePaste('late'), { once: true })
  })
  await expect(page.getByRole('status')).toContainText('Ctrl+X')
  expect((await readDocument(page))[2]).toEqual(['code_block', 'abc'])
  await page.evaluate(async () => {
    const fixture = window.codeBlockFixture
    fixture.run('paste')
    fixture.select(1)
    fixture.select(0, 3)
    window.dispatchEvent(new Event('late-paste'))
    await Promise.resolve()
  })
  expect((await readDocument(page))[2]).toEqual(['code_block', 'abc'])
})
