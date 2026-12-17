import { expect, type Page } from '@playwright/test'
import { readBody, selectCells, table, test } from './editor-coordinates'

const href = 'https://example.test/links?q=1#part'

// Use a native text control as the clipboard source without needing browser-specific permissions.
async function copyUrl(page: Page) {
  await page.evaluate(value => {
    const input = document.createElement('textarea')
    input.value = value
    document.body.append(input)
    input.select()
  }, href)
  await page.keyboard.press('Control+c')
  await page.locator('body > textarea').evaluate(input => input.remove())
}

test('normal paste links the selected text and one undo restores it', async ({ page }) => {
  await copyUrl(page)
  const before = await readBody(page)
  const prose = page.locator('.richtext-body p').first()
  await prose.click()
  await page.keyboard.press('Home')
  for (let i = 0; i < 5; ++i) await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe('Prose')
  await page.keyboard.press('Control+v')
  await expect(prose.locator('a')).toHaveText('Prose')
  await expect(prose.locator('a')).toHaveAttribute('href', href)
  await expect(prose).toHaveText('Prose before the blocks')
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(before)
  await page.keyboard.press('Control+Shift+z')
  await expect(prose.locator('a')).toHaveText('Prose')
})

test('URL paste marks a rectangle without replacing its cell values', async ({ page }) => {
  await copyUrl(page)
  await selectCells(page, 'C3', 'B2')
  const before = await readBody(page)
  await page.keyboard.press('Control+v')
  await expect(table(page).locator('a')).toHaveText(['B2', 'C2', 'B3', 'C3'])
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(before)
})

test('headings, captions and the plain paste shortcut keep URLs as text', async ({ page }) => {
  await copyUrl(page)
  for (const selector of ['h1', 'caption', 'p']) {
    const target = page.locator('.richtext-body ' + selector).first()
    await target.click()
    await page.keyboard.press('End')
    await page.keyboard.press(selector === 'p' ? 'Control+Shift+v' : 'Control+v')
    await expect(target).toContainText(href)
    await expect(target.locator('a')).toHaveCount(0)
  }
})
