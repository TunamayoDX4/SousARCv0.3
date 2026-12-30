import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'

let server: ViteDevServer
test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false, appType: 'custom',
    server: { host: '127.0.0.1', port: 0 }, logLevel: 'silent',
  })
  await server.listen()
})
test.afterAll(async () => { await server?.close() })

async function open(page: Page, query = '') {
  await page.route('**/fixture.html*', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><body><script type="module" src="/tests/e2e/fixtures/inline-deletion.ts"></script>' }))
  await page.goto(server.resolvedUrls!.local[0] + 'fixture.html' + query)
  await expect(page.locator('.ProseMirror')).toBeFocused()
  return page.locator('.ProseMirror p')
}

for (const [tag, shortcut] of [['code', 'Control+Backquote'], ['strong', 'Control+b']]) {
  test(`${tag} cancels before typing and stops after the last grapheme or range is removed`, async ({ page }) => {
    const p = await open(page)
    const key = (name: string) => page.keyboard.press(name)
    await key(shortcut)
    await key('Backspace')
    await key('a')
    await expect(p).toHaveText('La')
    await expect(p.locator(tag)).toHaveCount(0)
    for (const [value, keys] of [
      ['👩‍💻', ['Backspace']],
      ['か\u3099', ['ArrowLeft', 'Delete']],
      ['xy', ['Shift+ArrowLeft', 'Shift+ArrowLeft', 'Backspace']],
    ] as const) {
      await key(shortcut)
      await page.keyboard.insertText(value)
      await expect(p.locator(tag)).toHaveText(value)
      for (const name of keys) await key(name)
      // Firefox deletes the laptop and joiner first. A surviving character
      // must still carry the style, until the next native deletion.
      if (value === '👩‍💻' && (await p.textContent())?.endsWith('👩')) {
        await expect(p.locator(tag)).toHaveText('👩')
        await key('Backspace')
      }
      await expect(p.locator(tag)).toHaveCount(0)
      await key('b')
      await expect(p.locator(tag)).toHaveCount(0)
    }
    await expect(p).toHaveText('Labbb')
  })
}

test('Backspace and Delete remove one persisted empty atom at a time', async ({ page }) => {
  const p = await open(page, '?atom')
  await expect(p.locator('[data-ssdf-empty]')).toHaveCount(2)
  await page.keyboard.press('Backspace')
  await expect(p.locator('strong')).toHaveCount(0)
  await expect(p.locator('code [data-ssdf-empty]')).toHaveCount(1)
  await page.keyboard.press('Home')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Delete')
  await page.keyboard.press('x')
  await expect(p).toHaveText('Lx')
  await expect(p.locator('code, strong, [data-ssdf-empty]')).toHaveCount(0)
})

test('beforeinput cancels a pending mark and removes empty atoms once per input', async ({ page }) => {
  const p = await open(page, '?atom')
  const remove = (inputType: string) => p.evaluate((p, inputType) => !p.dispatchEvent(
    new InputEvent('beforeinput', { bubbles: true, cancelable: true, inputType })), inputType)
  await page.keyboard.press('Control+Backquote')
  expect(await remove('deleteContentBackward')).toBe(true)
  await expect(p.locator('[data-ssdf-empty]')).toHaveCount(2)
  expect(await remove('deleteContentBackward')).toBe(true)
  await expect(p.locator('[data-ssdf-empty]')).toHaveCount(1)
  await open(page, '?forward')
  expect(await remove('deleteContentForward')).toBe(true)
  await expect(p.locator('[data-ssdf-empty]')).toHaveCount(1)
  expect(await remove('deleteContentForward')).toBe(true)
  await expect(p.locator('[data-ssdf-empty]')).toHaveCount(0)
  await expect(p).toHaveText('L')
})
