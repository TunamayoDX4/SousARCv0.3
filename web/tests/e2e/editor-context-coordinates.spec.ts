import { expect, type Locator, type Page } from '@playwright/test'
import type { MenuSnapshot } from '../../src/reader/contextMenuTypes'
import type { EditableBody } from '../../src/reader/types'
import { cell, center, readBody, selectCells, table, test, type Point } from './editor-coordinates'

const menu = (page: Page) => page.getByRole('menu', { name: '本文の編集メニュー' })
const row = (page: Page, name: string) => menu(page).getByRole('menuitem', { name, exact: true })
const code = (page: Page) => page.getByRole('textbox', { name: 'コードブロックの本文' })
const rule = (page: Page) => page.locator('.richtext-body hr')
const confirmation = (page: Page) => page.getByRole('dialog', { name: '削除の確認' })
const current = (page: Page) => page.evaluate(() => window.sousarcDebug!.currentContextMenu())
const grantClipboard = (page: Page) => page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: new URL(page.url()).origin })

const inspect = (page: Page, point: Point) => page.evaluate(({ x, y }) => window.sousarcDebug!.contextMenuAt(x, y), point)

async function openAt(page: Page, point: Point): Promise<MenuSnapshot> {
  const snapshot = await inspect(page, point)
  expect(snapshot).not.toBeNull()
  expect(await current(page)).toBeNull()
  await page.mouse.click(point.x, point.y, { button: 'right' })
  await expect(menu(page)).toBeVisible()
  expect(await current(page)).toEqual(snapshot)
  await expect(menu(page).locator('hr, [role="menuitem"]')).toHaveText(
    snapshot!.items.map(item => item.kind === 'separator' ? '' : item.label))
  return snapshot!
}

async function dismiss(page: Page) {
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
  expect(await current(page)).toBeNull()
}

const ids = (snapshot: MenuSnapshot) => snapshot.items.map(item => item.kind === 'separator' ? '|' : item.id)
const clipboardIds = ['copy', 'cut', 'paste', 'paste-plain']
const formatIds = ['bold', 'italic', 'emphasis', 'small', 'strike', 'ruby', 'text_color', 'background_color']
const proseItems = [...clipboardIds, '|', ...formatIds]
const cellItems = (...commands: string[]) => [...proseItems, '|', ...commands, 'row', 'column', '|', 'delete-block']

const tableCommands = ['セル内で段落を分割', '表の詳細設定']

function expectTableItems(snapshot: MenuSnapshot, items: string[]) {
  expect(snapshot.items.filter(item => item.kind !== 'separator' && !tableCommands.includes(item.label))
    .map(item => item.kind === 'separator' ? '|' : item.id)).toEqual(items.filter(id => id !== '|'))
  expect(snapshot.items).toContainEqual(expect.objectContaining({ label: '表の詳細設定' }))
}

test('coordinate inspection matches the real context menu for each editor surface', async ({ page }) => {
  const prose = page.getByText('Prose before the blocks', { exact: true })
  const cases = [
    { name: 'prose', target: prose, items: proseItems },
    { name: 'table header', target: table(page).getByRole('columnheader', { name: 'B1' }), items: cellItems() },
    { name: 'table cell', target: table(page).getByRole('cell', { name: 'A2' }), items: cellItems() },
    { name: 'caption', target: table(page).locator('caption'), items: [...proseItems, '|', 'delete-block'] },
    { name: 'code', target: code(page).first(), items: ['copy', 'cut', 'paste', '|', 'delete-block'] },
    { name: 'rule', target: rule(page), items: [...clipboardIds, '|', 'delete-block'], copyDisabled: false },
  ]
  const before = await readBody(page)
  for (const { name, target, items, copyDisabled = true } of cases) {
    await test.step(name, async () => {
      const snapshot = await openAt(page, await center(target))
      if (name.startsWith('table') || name === 'caption') {
        expectTableItems(snapshot, items)
        if (name.startsWith('table')) expect(snapshot.items).toContainEqual(expect.objectContaining({ label: 'セル内で段落を分割' }))
      } else expect(ids(snapshot)).toEqual(items)
      await expect(menu(page).getByRole('separator')).toHaveCount(snapshot.items.filter(item => item.kind === 'separator').length)
      await expect(row(page, '貼り付け')).toBeEnabled()
      expect(snapshot.items[0]).toMatchObject({ id: 'copy', disabled: copyDisabled })
      if (copyDisabled) {
        await expect(row(page, 'コピー')).toBeDisabled()
        await expect(row(page, '切り取り')).toBeDisabled()
      }
      if (items.includes('delete-block')) {
        expect(snapshot.items.at(-1)).toMatchObject({ id: 'delete-block', danger: true, disabled: false })
        await expect(menu(page).getByRole('menuitem').last()).toHaveText('削除')
        await expect(row(page, '削除')).toHaveCSS('color', 'rgb(148, 24, 24)')
      }
      await dismiss(page)
    })
  }
  expect(await readBody(page)).toEqual(before)

  const select = page.getByRole('combobox', { name: 'コードブロックの言語' }).first()
  await select.evaluate(element => document.addEventListener('contextmenu', event => {
    const native = event.target === element && event.isTrusted && !event.defaultPrevented
    element.setAttribute('data-native-contextmenu', String(native))
  }, { once: true }))
  const point = await center(select)
  expect(await inspect(page, point)).toBeNull()
  await page.mouse.click(point.x, point.y, { button: 'right' })
  await expect(select).toHaveAttribute('data-native-contextmenu', 'true')
  expect(await current(page)).toBeNull()
  await expect(menu(page)).toHaveCount(0)
})

test('row and column submenus pair empty and clipboard insertions with additions', async ({ page }) => {
  const snapshot = await openAt(page, await center(cell(page, 'B2')))
  for (const [id, axis] of [['row', '行'], ['column', '列']]) {
    const label = axis + 'の操作'
    const labels = [`空の${axis}を挿入`, `空の${axis}を追加`, `${axis}をコピー`, `${axis}を切り取り`,
      `クリップボードの${axis}を挿入`, `クリップボードの${axis}を追加`]
    const commands = ['insert', 'add', 'copy', 'cut', 'paste', 'paste-after']
    expect(snapshot.items.find(item => item.kind === 'submenu' && item.id === id)).toMatchObject({
      label, items: commands.map((command, index) => ({ id: `${id}-${command}`, label: labels[index], disabled: false })),
    })
    await row(page, label).click()
    await expect(menu(page).getByRole('menu', { name: label }).getByRole('menuitem')).toHaveText(labels)
    await page.keyboard.press('Escape')
  }
  await dismiss(page)
})

test('inspection and Shift+F10 preserve the rectangle, right-click retargets only outside it', async ({ page }) => {
  await grantClipboard(page)
  await page.evaluate(() => navigator.clipboard.writeText('before inspection'))
  const before = await readBody(page)
  const selected = table(page).locator('.table-cell-selected')
  const rectangle = ['B2', 'C2', 'B3', 'C3']
  await selectCells(page, 'C3', 'B2')
  // D2 lies between the endpoints in document order but outside the rectangle.
  const outside = await center(cell(page, 'D2'))
  const prospective = await inspect(page, outside)
  expect(prospective?.items[0]).toMatchObject({ id: 'copy', disabled: true })
  expect(await current(page)).toBeNull()
  await expect(selected).toHaveText(rectangle)
  await expect(page.locator('.richtext-body')).toBeFocused()
  await expect(page.getByRole('button', { name: '取り消し', exact: true })).toBeDisabled()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('before inspection')
  expect(await readBody(page)).toEqual(before)

  const inside = await openAt(page, await center(cell(page, 'B3')))
  await expect(selected).toHaveText(rectangle)
  await expect(row(page, 'コピー')).toBeEnabled()
  await dismiss(page)
  await page.keyboard.press('Shift+F10')
  await expect(menu(page)).toBeVisible()
  expect(await current(page)).toEqual(inside)
  await expect(selected).toHaveText(rectangle)
  await dismiss(page)

  expect(await openAt(page, outside)).toEqual(prospective)
  await expect(selected).toHaveCount(0)
  await expect(table(page).locator('.table-cell-active')).toHaveText('D2')
  await dismiss(page)
  expect(await readBody(page)).toEqual(before)
  expectTableItems(inside, cellItems('cell-merge'))
  expectTableItems(prospective!, cellItems())
})

test('merging a reversed rectangle asks before discarding content, splitting keeps only the top left', async ({ page }) => {
  const before = await readBody(page)
  const rows = table(page).locator('tr')
  const alert = page.getByRole('alert')
  await selectCells(page, 'C3', 'B2')
  const snapshot = await openAt(page, await center(cell(page, 'C2')))
  expectTableItems(snapshot, cellItems('cell-merge'))
  const merge = row(page, 'セル結合')
  await expect(merge).toBeEnabled()
  await merge.click()
  await expect(alert).toContainText('左上')
  expect(await readBody(page)).toEqual(before)
  await page.getByRole('button', { name: 'キャンセル', exact: true }).click()
  await expect(alert).toHaveCount(0)
  expect(await readBody(page)).toEqual(before)
  await page.keyboard.press('Shift+F10')
  await expect(merge).toBeEnabled()
  await merge.click()
  await page.getByRole('button', { name: '結合する', exact: true }).click()
  const merged = table(page).locator('td[colspan="2"][rowspan="2"]')
  await expect(merged).toHaveText('B2')
  await expect(rows.nth(1).locator('td')).toHaveText(['A2', 'B2', 'D2'])
  await expect(rows.nth(2).locator('td')).toHaveText(['A3', 'D3'])
  const afterMerge = await readBody(page)

  await axisCommand(page, 'B2', '列', '空の列を追加')
  await expect(rows.nth(1).locator('td')).toHaveText(['A2', 'B2', '', 'D2'])
  await expect(rows.nth(1).locator('td').nth(2)).toHaveClass(/table-cell-active/)
  await expect(merged).toHaveText('B2')
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(afterMerge)

  await selectCells(page, 'D2', 'D3')
  const split = await openAt(page, await center(merged))
  expectTableItems(split, cellItems('cell-split'))
  await row(page, '結合の解除').click()
  await expect(rows.nth(1).locator('td')).toHaveText(['A2', 'B2', '', 'D2'])
  await expect(rows.nth(2).locator('td')).toHaveText(['A3', '', '', 'D3'])
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(afterMerge)
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(before)
})

async function axisCommand(page: Page, target: string, axis: string, command: string) {
  await openAt(page, await center(cell(page, target)))
  await row(page, axis + 'の操作').click()
  await expect(row(page, command)).toBeEnabled()
  await row(page, command).click()
}

test('blocked edits identify the crossing owner, partial merge or mixed header without changing the table', async ({ page }) => {
  await selectCells(page, 'B2', 'C3')
  await page.getByRole('tab', { name: 'テーブル編集' }).click()
  await page.getByRole('button', { name: 'セルを結合', exact: true }).click()
  await page.getByRole('button', { name: '結合する', exact: true }).click()
  await expect(cell(page, 'B2')).toHaveAttribute('rowspan', '2')
  const before = await readBody(page)
  const warning = table(page).locator('.table-cell-warning')
  const alert = page.getByRole('alert')
  await axisCommand(page, 'A3', '行', '空の行を挿入')
  await expect(alert).toContainText('またぐ')
  await expect(warning).toHaveText(['B2'])
  expect(await readBody(page)).toEqual(before)

  for (const { from, to, reason, cells } of [
    { from: 'A2', to: 'D2', reason: '一部', cells: ['B2'] },
    { from: 'A1', to: 'A2', reason: 'ヘッダセルと本文セル', cells: ['A1', 'A2'] },
  ]) {
    await selectCells(page, from, to)
    const snapshot = await openAt(page, await center(cell(page, from)))
    expectTableItems(snapshot, cellItems('cell-merge'))
    await row(page, 'セル結合').click()
    await expect(alert).toContainText(reason)
    await expect(warning).toHaveText(cells)
    await expect(page.getByRole('button', { name: '結合する', exact: true })).toHaveCount(0)
    expect(await readBody(page)).toEqual(before)
  }
})

for (const axis of ['行', '列']) {
  for (const { source, action, reverse } of [
    { source: '空の', action: '挿入', reverse: false }, { source: '空の', action: '追加', reverse: true },
    { source: 'クリップボードの', action: '挿入', reverse: true }, { source: 'クリップボードの', action: '追加', reverse: false },
    { source: 'リボンで', action: '追加', reverse: true },
  ]) {
    const command = `${source}${axis}を${action}`
    test(`${command} uses the rectangle edge, positions the cursor and undoes in one step`, async ({ page }) => {
      const before = await readBody(page)
      const after = action === '追加'
      const fromClipboard = source === 'クリップボードの'
      if (fromClipboard) {
        await grantClipboard(page)
        const html = axis === '行' ? '<table><tr><td>X</td><td>Y</td></tr></table>'
          : '<table><tr><td>X</td></tr><tr><td>Y</td></tr></table>'
        await page.evaluate(html => navigator.clipboard.write([new ClipboardItem({
          'text/html': new Blob([html], { type: 'text/html' }),
        })]), html)
      }
      // Always open the menu at the corner opposite the requested edge.
      await selectCells(page, reverse ? 'C3' : 'B2', reverse ? 'B2' : 'C3')
      if (source === 'リボンで') {
        await page.getByRole('tab', { name: 'テーブル編集' }).click()
        await page.getByRole('button', { name: axis + 'を追加', exact: true }).click()
      } else await axisCommand(page, after ? 'B2' : 'C3', axis, command)

      const expected = [
        ['A1', 'B1', 'C1', 'D1'], ['A2', 'B2', 'C2', 'D2'],
        ['A3', 'B3', 'C3', 'D3'], ['A4', 'B4', 'C4', 'D4'],
      ]
      const band = fromClipboard ? ['X', 'Y', '', ''] : ['', '', '', '']
      const line = after ? 3 : 1
      if (axis === '行') expected.splice(line, 0, band)
      else expected.forEach((cells, index) => cells.splice(line, 0, band[index]))
      const rows = table(page).locator('tr')
      await expect(table(page).locator('th, td')).toHaveCount(expected.flat().length)
      expect(await rows.evaluateAll(rows => rows.map(row =>
        Array.from(row.querySelectorAll('th, td'), cell => cell.textContent)))).toEqual(expected)
      const cursor = rows.nth(axis === '行' ? line : 1).locator('td').nth(axis === '行' ? 1 : line)
      await expect(cursor).toHaveClass(/table-cell-active/)
      await page.keyboard.press('Control+z')
      await expect.poll(() => readBody(page)).toEqual(before)
    })
  }
}

async function expectDeletedAndUndo(page: Page, before: EditableBody, identity: string) {
  const root = before['doc-root']
  const children = root.children.filter(block => (block.type === 'table' ? block.header.metadata.key : 'key' in block ? block.key : block.anchor) !== identity)
  expect(children).toHaveLength(root.children.length - 1)
  await expect.poll(() => readBody(page)).toEqual({ ...before, 'doc-root': { ...root, children } })
  await expect(page.locator('.richtext-body')).toBeFocused()
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(before)
}

test('nonempty table and code deletion can be canceled, dismissed with Escape, confirmed and undone', async ({ page }) => {
  const before = await readBody(page)
  const dialog = confirmation(page)
  const cancel = dialog.getByRole('button', { name: 'キャンセル' })
  for (const { target, identity, label } of [
    { target: table(page).locator('caption'), identity: 'filled-table', label: '表' },
    { target: code(page).first(), identity: 'filled-code', label: 'コードブロック' },
  ]) {
    async function askToDelete() {
      await openAt(page, await center(target))
      await row(page, '削除').click()
      await expect(dialog).toContainText(`${label}とその内容を削除しますか？`)
      await expect(cancel).toBeFocused()
      await expect(menu(page)).toHaveCount(0)
    }

    await askToDelete()
    await cancel.click()
    await expect(dialog).toHaveCount(0)
    expect(await readBody(page)).toEqual(before)

    await askToDelete()
    await page.keyboard.press('Escape')
    await expect(dialog).toHaveCount(0)
    expect(await readBody(page)).toEqual(before)

    await askToDelete()
    await dialog.getByRole('button', { name: '削除', exact: true }).click()
    await expect(dialog).toHaveCount(0)
    await expectDeletedAndUndo(page, before, identity)
  }
})

test('empty table, empty code and rule delete immediately and each undo restores the document', async ({ page }) => {
  const before = await readBody(page)
  for (const { target, identity } of [
    { target: table(page, 'empty-table').getByRole('cell'), identity: 'empty-table' },
    { target: code(page).last(), identity: 'empty-code' },
    { target: rule(page), identity: 'rule' },
  ]) {
    await openAt(page, await center(target))
    await row(page, '削除').click()
    await expect(confirmation(page)).toHaveCount(0)
    await expectDeletedAndUndo(page, before, identity)
  }
})

async function codeCharacter(line: Locator, offset: number): Promise<Point> {
  await line.scrollIntoViewIfNeeded()
  return line.evaluate((element, offset) => {
    const range = document.createRange()
    range.setStart(element.firstChild!, offset)
    range.setEnd(element.firstChild!, offset + 1)
    const rect = range.getBoundingClientRect()
    return { x: Math.floor(rect.x + rect.width / 2), y: Math.floor(rect.y + rect.height / 2) }
  }, offset)
}

test('the real code menu copies and cuts the selection and pastes only plain text', async ({ page }) => {
  await grantClipboard(page)
  const editor = code(page).first()
  const line = editor.locator('.cm-line').first()
  const selection = () => page.evaluate(() => window.getSelection()!.toString())
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText())
  const before = await readBody(page)

  await editor.click()
  await page.keyboard.press('Home')
  for (let i = 0; i < 'alpha'.length; i++) await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(selection).toBe('alpha')
  await page.evaluate(() => navigator.clipboard.writeText('clipboard before inspection'))

  const outside = await codeCharacter(line, 8)
  expect((await inspect(page, outside))?.items[0]).toMatchObject({ id: 'copy', disabled: true })
  expect(await selection()).toBe('alpha')
  await expect(editor).toBeFocused()
  expect(await clipboard()).toBe('clipboard before inspection')
  expect(await readBody(page)).toEqual(before)

  const inside = await codeCharacter(line, 2)
  expect((await openAt(page, inside)).items[0]).toMatchObject({ id: 'copy', disabled: false })
  await row(page, 'コピー').click()
  await expect.poll(clipboard).toBe('alpha')
  expect(await readBody(page)).toEqual(before)

  await openAt(page, inside)
  await row(page, '切り取り').click()
  await expect.poll(() => line.textContent()).toBe(' bravo')
  await expect(editor).toBeFocused()
  await page.keyboard.press('Shift+End')
  await expect.poll(selection).toBe(' bravo')
  await page.evaluate(() => navigator.clipboard.write([new ClipboardItem({
    'text/plain': new Blob(['<b>leaf</b>\r\n\tend'], { type: 'text/plain' }),
    'text/html': new Blob(['<strong>different HTML</strong>'], { type: 'text/html' }),
  })]))

  await openAt(page, await codeCharacter(line, 3))
  await row(page, '貼り付け').click()
  const root = before['doc-root']
  const children = root.children.map(block => block.type === 'code_block' && block.key === 'filled-code'
    ? { ...block, text: '<b>leaf</b>\n\tend' } : block)
  await expect.poll(() => readBody(page)).toEqual({ ...before, 'doc-root': { ...root, children } })
})

test('menu inspection sees a backwards selection before selectionchange reaches the editor', async ({ page }) => {
  const target = cell(page, 'A2')
  await target.click()
  const result = await target.locator('[data-ssdf-text]').evaluate(el => {
    const text = el.firstChild!
    const selection = window.getSelection()!
    selection.setBaseAndExtent(text, 2, text, 1)
    const rect = selection.getRangeAt(0).getBoundingClientRect()
    const snapshot = window.sousarcDebug!.contextMenuAt(rect.left + rect.width / 2, rect.top + rect.height / 2)
    return { copy: snapshot?.items[0], text: selection.toString(), anchor: selection.anchorOffset, head: selection.focusOffset }
  })
  expect(result).toMatchObject({ copy: { id: 'copy', disabled: false }, text: '2', anchor: 2, head: 1 })
  await expect(page.locator('.richtext-body')).toBeFocused()
  expect(await current(page)).toBeNull()
})

for (const surface of ['wrapped paragraph', 'single cell', 'middle code line']) {
  test(`only painted text in a ${surface} keeps the selection on right-click`, async ({ page }) => {
    const isCode = surface === 'middle code line'
    const isCell = surface === 'single cell'
    let line: Locator
    if (isCode) {
      await code(page).first().click()
      await page.keyboard.press('Control+a')
      await page.keyboard.insertText('alpha\nfoo\nomega')
      await expect(page.getByTestId('body')).toContainText('omega')
      await page.keyboard.press('Control+a')
      line = code(page).first().locator('.cm-line').nth(1)
    } else {
      if (!isCell) await page.addStyleTag({ content: '.richtext-body p { width: 132px }' })
      line = isCell ? cell(page, 'A2') : page.locator('.richtext-body p').first()
      const last = await line.locator('[data-ssdf-text]').evaluate(el => {
        const rect = Array.from(el.getClientRects()).at(-1)!
        return { x: rect.right - 1, y: rect.top + rect.height / 2 }
      })
      await page.mouse.click(last.x, last.y)
      await page.keyboard.press('End')
      for (let i = 0; i < (isCell ? 1 : 18); i++) await page.keyboard.press('Shift+ArrowLeft')
    }
    const before = await readBody(page)
    const selection = () => page.evaluate(() => window.getSelection()?.toString())
    const original = await selection()
    expect(original).toContain(isCode ? 'foo' : isCell ? '2' : 'blocks')
    const { inside, blank, fragments } = await line.evaluate(el => {
      const text = el.querySelector('[data-ssdf-text]') ?? el
      const range = document.createRange()
      range.selectNodeContents(text)
      const rects = Array.from(range.getClientRects())
      const last = rects.at(-1)!
      const y = (last.top + last.bottom) / 2
      return { inside: { x: last.right - 2, y }, blank: { x: el.getBoundingClientRect().right - 4, y }, fragments: rects.length }
    })
    if (!isCode && !isCell) expect(fragments).toBeGreaterThan(1)
    expect(blank.x - inside.x).toBeGreaterThan(10)
    expect((await inspect(page, inside))?.items[0]).toMatchObject({ id: 'copy', disabled: false })
    expect((await inspect(page, blank))?.items[0]).toMatchObject({ id: 'copy', disabled: true })
    expect(await selection()).toBe(original)
    await openAt(page, inside)
    await expect(row(page, 'コピー')).toBeEnabled()
    await dismiss(page)
    await openAt(page, blank)
    await expect(row(page, 'コピー')).toBeDisabled()
    await expect(row(page, '切り取り')).toBeDisabled()
    await dismiss(page)
    expect(await readBody(page)).toEqual(before)
  })
}

test('ribbon state and link editing follow the selected cells across row boundaries', async ({ page }) => {
  const bold = page.getByRole('button', { name: '太字', exact: true })
  const link = page.getByRole('button', { name: '外部リンク', exact: true })
  const dialog = page.getByRole('dialog', { name: 'リンクの編集' })
  const href = 'https://example.com/cells'
  await cell(page, 'D2').click()
  await page.keyboard.press('Shift+Home')
  await page.keyboard.press('Control+b')
  await expect(cell(page, 'D2').locator('strong')).toHaveText('D2')
  await selectCells(page, 'B2', 'C3')
  await expect(bold).toHaveAttribute('aria-pressed', 'false')
  const before = await readBody(page)
  await link.click()
  await dialog.getByLabel('外部リンク先').fill(href)
  await dialog.getByRole('button', { name: 'リンクを適用' }).click()
  await expect(table(page).locator('a')).toHaveText(['B2', 'C2', 'B3', 'C3'])
  await expect(link).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByTestId('body')).toContainText(href)
  const linked = await readBody(page)
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(before)
  await page.keyboard.press('Control+Shift+z')
  await expect.poll(() => readBody(page)).toEqual(linked)
  await selectCells(page, 'C3', 'B2')
  await link.click()
  await expect(dialog.getByLabel('外部リンク先')).toHaveValue(href)
  await dialog.getByRole('button', { name: 'リンクを解除' }).click()
  await expect.poll(() => readBody(page)).toEqual(before)
  await page.keyboard.press('Control+z')
  await expect.poll(() => readBody(page)).toEqual(linked)
  await selectCells(page, 'D2', 'C3')
  await expect(link).toHaveAttribute('aria-pressed', 'false')
  await link.click()
  await expect(dialog.getByLabel('外部リンク先')).toHaveValue('')
  await dialog.getByRole('button', { name: 'リンクを解除' }).click()
  await expect(table(page).locator('a')).toHaveText(['B2', 'B3'])
  await expect(cell(page, 'D2').locator('strong')).toHaveText('D2')
})
