import { expect, type Page } from '@playwright/test'
import { cell, center, readBody, table, test } from './editor-coordinates'

test.use({ browserName: 'chromium' })

// This fixture has short, human-readable keys. Keep evaluation deterministic
// and optionally leave the editor waiting while the dialog preview still works.
async function formulas(page: Page, pending = false) {
  await page.route('**/src/functions/formula.worker.ts*', route => route.fulfill({
    contentType: 'text/javascript',
    body: `self.onmessage = ({ data: { id, key } }) => {
      if (!key && ${pending}) return
      const value = { kind: 'number', text: '42' }
      self.postMessage({ id, languageVersion: key ? 1 : undefined, results: key ? { [key]: value } : { A2: value, B2: value } })
    }`,
  }))
  for (const name of ['A2', 'B2']) {
    await cell(page, name).click()
    await page.getByRole('tab', { name: '関数', exact: true }).click()
    await page.getByRole('button', { name: '関数セルに切り替え' }).click()
    const dialog = page.locator('dialog.formula-window')
    await dialog.locator('textarea').fill(' 6 * 7 ')
    await dialog.getByRole('button', { name: '内容を置き換えて確定' }).click()
    await expect(dialog).toBeHidden()
  }
  await expect(table(page).locator('.function-value')).toHaveText(pending ? ['…', '…'] : ['42', '42'])
}

for (const pending of [false, true]) {
  test(`moving the selected table by its caption keeps its formulas and keys (pending=${pending})`, async ({ page }) => {
    await formulas(page, pending)
    const before = await readBody(page)
    const blocks = before['doc-root'].children
    const caption = table(page).locator('caption')
    for (let i = 0; i < 2; i++) await caption.click({ modifiers: ['Control'], position: { x: 8, y: 10 } })
    await expect(table(page)).toHaveClass(/ProseMirror-selectednode/)
    const payload = await page.evaluateHandle(() => {
      const data: string[] = []
      document.addEventListener('dragstart', event => {
        for (const type of ['text/html', 'text/plain']) data.push(event.dataTransfer!.getData(type))
      }, { once: true })
      return data
    })
    const target = await center(page.locator('.richtext-body h1'))
    const source = (await caption.boundingBox())!
    await page.mouse.move(source.x + 50, source.y + 14)
    await page.mouse.down()
    // Cross Chromium's drag threshold while the pointer is still on the caption.
    await page.mouse.move(source.x + 50, source.y, { steps: 7 })
    await page.mouse.move(target.x, target.y, { steps: 14 })
    await page.mouse.up()
    await expect.poll(async () => (await readBody(page))['doc-root'].children).toEqual([blocks[1], blocks[0], ...blocks.slice(2)])
    const data = await payload.jsonValue()
    expect(data).toHaveLength(2)
    expect(data.join('')).not.toMatch(/6 \* 7|function_cell|formula/)
    if (!pending) expect(data[1]).toContain('42')
    await page.keyboard.press('Control+z')
    await expect.poll(() => readBody(page)).toEqual(before)
  })
}

test('menu and keyboard URL paste both confirm formula loss and replace the same cells', async ({ page, editorOrigin }) => {
  await formulas(page)
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: editorOrigin })
  const url = 'https://example.test/link'
  await page.evaluate(text => navigator.clipboard.writeText(text), url)
  const before = await readBody(page)
  const cells = table(page).locator('td')
  for (const mixed of [false, true]) {
    for (const menu of [true, false]) {
      const start = mixed ? 1 : 0
      await cells.nth(start).click()
      await page.keyboard.press('Shift+ArrowRight')
      await expect(table(page).locator('.table-cell-selected')).toHaveCount(2)
      const messages: string[] = []
      page.once('dialog', async dialog => {
        messages.push(dialog.message())
        await dialog.accept()
      })
      if (menu) {
        await cells.nth(start).click({ button: 'right' })
        await page.getByRole('menuitem', { name: '貼り付け', exact: true }).click()
      } else await page.keyboard.press('Control+v')
      await expect.poll(() => messages.length).toBe(1)
      expect(messages[0]).toMatch(new RegExp(`関数セル${mixed ? 1 : 2}件.*貼り付け`))
      await expect(cells.nth(start)).toHaveText('')
      await expect(cells.nth(start + 1)).toHaveText(url)
      await expect(cells.nth(start + 1).locator('a')).toHaveCount(0)
      await page.keyboard.press('Control+z')
      await expect.poll(() => readBody(page)).toEqual(before)
    }
  }
  // The same menu action still links the existing text in an ordinary rectangle.
  await cells.nth(2).click()
  await page.keyboard.press('Shift+ArrowRight')
  await cells.nth(2).click({ button: 'right' })
  await page.getByRole('menuitem', { name: '貼り付け', exact: true }).click()
  await expect(table(page).locator('a')).toHaveText(['C2', 'D2'])
})
