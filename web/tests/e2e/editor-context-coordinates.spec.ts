import { expect, test, type Locator, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type { MenuSnapshot } from '../../src/reader/contextMenuTypes'
import type { EditableBody } from '../../src/reader/types'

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

test.beforeEach(async ({ page }) => {
  await page.route('**/src/App.tsx*', route => route.fulfill({ contentType: 'text/javascript',
    body: "export { default } from '/tests/e2e/fixtures/editor-context-coordinates.tsx'" }))
  await page.route('**/editor-context-coordinates.html', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><div id="root"></div><script type="module" src="/src/main.tsx"></script>' }))
  await page.goto(`${origin}editor-context-coordinates.html`)
  await expect(page.locator('.richtext-body h1')).toHaveText('Context menu fixture')
})

const menu = (page: Page) => page.getByRole('menu', { name: '本文の編集メニュー' })
const row = (page: Page, name: string) => menu(page).getByRole('menuitem', { name, exact: true })
const table = (page: Page, anchor = 'filled-table') => page.locator(`.richtext-body .reader-table[data-anchor="${anchor}"]`)
const code = (page: Page) => page.getByRole('textbox', { name: 'コードブロックの本文' })
const rule = (page: Page) => page.locator('.richtext-body hr')
const confirmation = (page: Page) => page.getByRole('dialog', { name: '削除の確認' })
const current = (page: Page) => page.evaluate(() => window.sousarcDebug!.currentContextMenu())
const readBody = async (page: Page): Promise<EditableBody> => JSON.parse((await page.getByTestId('body').textContent())!)
type Point = { x: number; y: number }

async function center(target: Locator): Promise<Point> {
  await target.scrollIntoViewIfNeeded()
  const { x, y, width, height } = (await target.boundingBox())!
  return { x: Math.floor(x + width / 2), y: Math.floor(y + height / 2) }
}

const inspect = (page: Page, point: Point) => page.evaluate(({ x, y }) => window.sousarcDebug!.contextMenuAt(x, y), point)

async function openAt(page: Page, point: Point): Promise<MenuSnapshot> {
  const snapshot = await inspect(page, point)
  expect(snapshot).not.toBeNull()
  expect(await current(page)).toBeNull()
  await page.mouse.click(point.x, point.y, { button: 'right' })
  await expect(menu(page)).toBeVisible()
  expect(await current(page)).toEqual(snapshot)
  return snapshot!
}

async function dismiss(page: Page) {
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
  expect(await current(page)).toBeNull()
}

const ids = (snapshot: MenuSnapshot) => snapshot.items.map(item => item.kind === 'separator' ? '|' : item.id)
const clipboardIds = ['copy', 'cut', 'paste', 'paste-plain']
const formatIds = ['bold', 'italic', 'emphasis', 'small', 'strike']

test('coordinate inspection matches the real context menu for each editor surface', async ({ page }) => {
  const prose = page.getByText('Prose before the blocks', { exact: true })
  const proseItems = [...clipboardIds, '|', ...formatIds]
  const cells = [...proseItems, 'row', 'column', '|', 'delete-block']
  const cases = [
    { name: 'prose', target: prose, items: proseItems },
    { name: 'table header', target: table(page).getByRole('columnheader', { name: 'Header two' }), items: cells },
    { name: 'table cell', target: table(page).getByRole('cell', { name: 'Cell one' }), items: cells },
    { name: 'caption', target: table(page).locator('caption'), items: [...proseItems, '|', 'delete-block'] },
    { name: 'code', target: code(page).first(), items: ['copy', 'cut', 'paste', '|', 'delete-block'] },
    { name: 'rule', target: rule(page), items: [...clipboardIds, '|', 'delete-block'], copyDisabled: false },
  ]
  const before = await readBody(page)
  for (const { name, target, items, copyDisabled = true } of cases) {
    await test.step(name, async () => {
      const snapshot = await openAt(page, await center(target))
      expect(ids(snapshot)).toEqual(items)
      await expect(menu(page).getByRole('separator')).toHaveCount(items.filter(id => id === '|').length)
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

async function expectDeletedAndUndo(page: Page, before: EditableBody, identity: string) {
  const root = before['doc-root']
  const children = root.children.filter(block => ('key' in block ? block.key : block.anchor) !== identity)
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
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: new URL(origin).origin })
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
