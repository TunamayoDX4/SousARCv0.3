import { expect, type Page } from '@playwright/test'
import { cell, center, readBody, selectCells, table, test, type Point } from './editor-coordinates'

const selected = (page: Page) => table(page).locator('.table-cell-selected')
const text = (page: Page, key: string) => page.locator(`.richtext-body span[data-ssdf-text="${key}-text"]`)

async function press(page: Page, start: Point) {
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
}

async function release(page: Page, end: Point, steps = 1) {
  await page.mouse.move(end.x, end.y, { steps })
  await page.mouse.up()
}

async function skipMove(page: Page) {
  // Move the real pointer but let only the final release reach the editor.
  await page.evaluate(() => {
    for (const type of ['pointermove', 'mousemove']) {
      window.addEventListener(type, e => e.stopImmediatePropagation(), { capture: true, once: true })
    }
  })
}

async function dragAcrossCells(page: Page, from: string, to: string) {
  const start = await center(cell(page, from))
  const end = await center(cell(page, to))
  await press(page, start)
  await release(page, end, 8)
}

for (const mode of ['small steps', 'one jump', 'release only']) {
  test(`a fresh rectangle starts on D2 and A3 outside B2:C3 with ${mode}`, async ({ page }) => {
    const before = await readBody(page)
    for (const [from, to, source, dest, cells] of [
      ['B2', 'C3', 'D2', 'D4', ['D2', 'D3', 'D4']],
      ['C3', 'B2', 'A3', 'A1', ['A1', 'A2', 'A3']],
    ] as const) {
      await selectCells(page, from, to)
      await expect(selected(page)).toHaveText(['B2', 'C2', 'B3', 'C3'])
      const start = await center(text(page, source))
      const end = await center(cell(page, dest))
      await press(page, start)
      if (mode === 'small steps') {
        for (const dx of [2, 5, 7, 10]) await page.mouse.move(start.x + dx, start.y + 1)
      } else if (mode === 'release only') await skipMove(page)
      await page.mouse.move(end.x, end.y, { steps: mode === 'small steps' ? 12 : 1 })
      if (mode !== 'release only') await expect(cell(page, dest)).toHaveClass(/table-cell-hover/)
      await page.mouse.up()
      await expect(selected(page)).toHaveText([...cells])
    }
    await page.keyboard.press('Shift+ArrowRight')
    await expect(selected(page)).toHaveText(['A1', 'B1', 'A2', 'B2', 'A3', 'B3'])
    expect(await readBody(page)).toEqual(before)
    await expect(page.getByRole('button', { name: '取り消し', exact: true })).toBeDisabled()
  })
}

test('first drag and reselection project the release onto the original table, including across the caption', async ({ page }) => {
  const before = await readBody(page)
  const other = await center(table(page, 'empty-table').getByRole('cell'))
  const bottom = await center(cell(page, 'D4'))
  const top = await center(table(page).locator('caption'))
  const left = await center(cell(page, 'A1'))
  await press(page, await center(cell(page, 'C2')))
  await skipMove(page)
  await release(page, { x: bottom.x, y: other.y })
  await expect(selected(page)).toHaveText(['C2', 'D2', 'C3', 'D3', 'C4', 'D4'])
  await press(page, await center(text(page, 'B3')))
  await release(page, { x: left.x, y: top.y })
  await expect(selected(page)).toHaveText(['A1', 'B1', 'A2', 'B2', 'A3', 'B3'])
  await press(page, bottom)
  await page.mouse.move(1, top.y - 30)
  await expect(selected(page)).toHaveCount(16)
  const back = await center(cell(page, 'C4'))
  await release(page, back)
  await expect(selected(page)).toHaveText(['C4', 'D4'])
  await cell(page, 'C4').click()
  await expect(table(page).locator('.table-cell-active')).toHaveText('C4')
  expect(await readBody(page)).toEqual(before)
})

for (const { from, to, source, target, copy } of [
  { from: 'B2', to: 'C3', source: 'C2', target: 'prose', copy: false },
  { from: 'C3', to: 'B2', source: 'C2', target: 'prose', copy: true },
  { from: 'B2', to: 'C3', source: 'B3', target: 'outside', copy: false },
]) {
  const gesture = `${copy ? 'copy' : 'move'} ${from}:${to} from ${source} to ${target}`
  test(`native table drag cannot ${gesture}`, async ({ page, browserName }) => {
    const before = await readBody(page)
    const selected = table(page).locator('.table-cell-selected')
    const rectangle = ['B2', 'C2', 'B3', 'C3']
    const undo = page.getByRole('button', { name: '取り消し', exact: true })
    await dragAcrossCells(page, from, to)
    await expect(selected).toHaveText(rectangle)
    await expect(undo).toBeDisabled()

    const start = await center(text(page, source))
    const end = target === 'outside' ? { x: 2, y: 3 } : await center(text(page, target))
    // Keep the actual events so defaultPrevented is read after the editor has handled them.
    const events = await page.evaluateHandle(() => {
      const log: DragEvent[] = []
      document.addEventListener('dragstart', event => log.push(event), true)
      document.addEventListener('drop', event => log.push(event), true)
      return log
    })

    await page.mouse.move(start.x, start.y)
    // Firefox suppresses dragstart on Ctrl+mousedown. Press Ctrl just after mousedown there.
    const ctrlAtStart = copy && browserName !== 'firefox'
    if (ctrlAtStart) await page.keyboard.down('Control')
    await page.mouse.down()
    if (copy && !ctrlAtStart) await page.keyboard.down('Control')
    // Exercise the native drag threshold in small steps on modified presses.
    for (const dx of [2, 5, 7, 10]) await page.mouse.move(start.x + dx, start.y + 1)
    await page.mouse.move(end.x, end.y, { steps: 14 })
    await page.mouse.move(end.x + 1, end.y)
    await page.mouse.up()
    if (copy) await page.keyboard.up('Control')

    const recorded = await events.evaluate(log => log.map(({ type, isTrusted, defaultPrevented, ctrlKey }) =>
      ({ type, isTrusted, defaultPrevented, ctrlKey })))
    // A plain press is claimed before a native drag can start. Ctrl at
    // press time exercises the dragstart guard on the native path.
    expect(recorded).toEqual(ctrlAtStart
      ? [{ type: 'dragstart', isTrusted: true, defaultPrevented: true, ctrlKey: true }] : [])
    await expect(page.locator('.richtext-body table')).toHaveCount(2)
    expect(await readBody(page)).toEqual(before)
    await expect(undo).toBeDisabled()
    await expect(selected).toHaveText(rectangle)

    // Extending from the original head distinguishes the two directions of the same rectangle.
    await page.keyboard.press('Shift+ArrowRight')
    await expect(selected).toHaveText(to === 'C3' ? ['B2', 'C2', 'D2', 'B3', 'C3', 'D3'] : ['C2', 'C3'])
    await dragAcrossCells(page, 'A4', 'B4')
    await expect(selected).toHaveText(['A4', 'B4'])
    await cell(page, 'D4').click()
    await expect(table(page).locator('.table-cell-active')).toHaveText('D4')
  })
}

test('the visible edge is used immediately and holding outside scrolls both axes up to the table edge', async ({ page }) => {
  const before = await readBody(page)
  await page.addStyleTag({ content: `
    .richtext-stage { width: 310px; height: 148px; overflow: auto; flex: none }
    .reader-table :is(td,th) { min-width: 145px; height: 68px }
  ` })
  const stage = page.locator('.richtext-stage')
  await cell(page, 'A1').evaluate(el => el.scrollIntoView({ block: 'start', inline: 'nearest' }))
  const start = await center(cell(page, 'A1'))
  const view = (await stage.boundingBox())!
  const end = { x: view.x + view.width + 40, y: view.y + view.height + 40 }
  await press(page, start)
  await skipMove(page)
  await release(page, end)
  await expect(selected(page)).toHaveText(['A1', 'B1', 'A2', 'B2'])
  await cell(page, 'A1').click()
  const scroll = () => stage.evaluate(el => [el.querySelector('.reader-table')!.scrollLeft, el.scrollTop])
  const initial = await scroll()
  await press(page, start)
  await page.mouse.move(end.x, end.y)
  await expect(selected(page)).toHaveCount(16)
  await expect.poll(() => cell(page, 'D4').evaluate(el => {
    const rect = el.getBoundingClientRect()
    const wrap = el.closest('.reader-table')!
    const stage = el.closest('.richtext-stage')!
    return rect.right <= wrap.getBoundingClientRect().left + wrap.clientWidth + 1 &&
      rect.bottom <= stage.getBoundingClientRect().top + stage.clientHeight + 1
  })).toBe(true)
  const [x, y] = await scroll()
  expect(x).toBeGreaterThan(initial[0])
  expect(y).toBeGreaterThan(initial[1])
  await page.mouse.move(view.x - 5, view.y - 5)
  // Collapsed cell borders may round to a different device pixel on return.
  await expect.poll(async () => (await scroll()).every((pos, i) => Math.abs(pos - initial[i]) <= 1)).toBe(true)
  await page.mouse.up()
  await expect(selected(page)).toHaveCount(0)
  expect(await readBody(page)).toEqual(before)
})

test('interrupted gestures release their listeners and the following press selects normally', async ({ page }) => {
  const before = await readBody(page)
  for (const reason of ['pointercancel', 'Escape', 'blur']) {
    const start = await center(cell(page, 'B2'))
    const middle = await center(cell(page, 'C3'))
    const end = await center(cell(page, 'D4'))
    if (reason === 'pointercancel') {
      await page.evaluate(() => window.addEventListener('pointerdown', e => {
        document.body.dataset.pointer = String(e.pointerId)
      }, { capture: true, once: true }))
    }
    await press(page, start)
    await page.mouse.move(middle.x, middle.y)
    await expect(selected(page)).toHaveCount(4)
    if (reason === 'Escape') await page.keyboard.press('Escape')
    else if (reason === 'blur') await page.evaluate(() => window.dispatchEvent(new Event('blur')))
    else await page.evaluate(() => document.dispatchEvent(new PointerEvent('pointercancel', {
      pointerId: Number(document.body.dataset.pointer), pointerType: 'mouse', isPrimary: true, bubbles: true,
    })))
    await release(page, end)
    await expect(selected(page)).toHaveText(['B2', 'C2', 'B3', 'C3'])
    await dragAcrossCells(page, 'A4', 'B4')
    await expect(selected(page)).toHaveText(['A4', 'B4'])
  }
  expect(await readBody(page)).toEqual(before)
})

test('selected cell text can still be moved by native drag and undone', async ({ page }) => {
  const before = await readBody(page)
  const start = await center(text(page, 'B2'))
  const end = await center(cell(page, 'C2'))
  await cell(page, 'B2').click()
  await page.keyboard.press('Shift+Home')
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe('B2')
  await press(page, start)
  for (const dx of [2, 5, 7, 10]) await page.mouse.move(start.x + dx, start.y + 1)
  await release(page, end, 14)
  await expect(table(page).locator('tbody tr').first().locator('td')).toHaveText(['A2', '', 'C2B2', 'D2'])
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(before)
})

test('single-cell text drags, word clicks and whole-cell clicks keep their text semantics', async ({ page }) => {
  const target = table(page).locator('tbody tr').first().locator('td').nth(1)
  await target.click()
  await page.keyboard.press('Shift+Home')
  await page.keyboard.insertText('first second')
  await expect(page.getByTestId('body')).toContainText('first second')
  const before = await readBody(page)
  const selectedText = () => page.evaluate(() => getSelection()?.toString())
  const bounds = (await target.locator('span').first().boundingBox())!
  const y = bounds.y + bounds.height / 2
  await press(page, { x: bounds.x - 2, y })
  await release(page, { x: bounds.x + bounds.width + 3, y })
  await expect.poll(selectedText).toBe('first second')
  await cell(page, 'D2').click()
  const x = bounds.x + bounds.width * .75
  await page.mouse.dblclick(x, y)
  await expect.poll(selectedText).toBe('second')
  await cell(page, 'D2').click()
  await page.mouse.click(x, y, { clickCount: 3 })
  await expect.poll(selectedText).toBe('first second')
  await expect(selected(page)).toHaveCount(0)
  expect(await readBody(page)).toEqual(before)
})

test('a partially selected merged cell is protected across its full height, and split empty cells can anchor a drag', async ({ page }) => {
  await selectCells(page, 'B2', 'C3')
  await page.getByRole('tab', { name: 'テーブル編集' }).click()
  await page.getByRole('button', { name: 'セルを結合', exact: true }).click()
  await page.getByRole('button', { name: '結合する', exact: true }).click()
  const merged = table(page).locator('td[colspan="2"][rowspan="2"]')
  await expect(merged).toHaveText('B2')
  await expect(page.getByTestId('body')).toContainText('"rowspan":2')
  const before = await readBody(page)
  await dragAcrossCells(page, 'A2', 'D2')
  await expect(selected(page)).toHaveText(['A2', 'B2', 'D2'])
  const rect = (await merged.boundingBox())!
  await press(page, { x: rect.x + rect.width - 5, y: rect.y + rect.height - 5 })
  await release(page, await center(cell(page, 'A4')))
  await expect(selected(page)).toHaveText(['A2', 'B2', 'D2'])
  expect(await readBody(page)).toEqual(before)

  await merged.click()
  await page.getByRole('button', { name: '結合を解除', exact: true }).click()
  const empty = table(page).locator('tbody tr').first().locator('td').nth(2)
  await expect(empty).toBeEmpty()
  await press(page, await center(empty))
  await release(page, await center(text(page, 'D3')))
  await expect(selected(page)).toHaveText(['', 'D2', '', 'D3'])
})
