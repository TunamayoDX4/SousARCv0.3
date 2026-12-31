import { expect, test, type Locator, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'

let server: ViteDevServer
let origin: string

test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false,
    server: { host: '127.0.0.1', port: 0 }, appType: 'custom', logLevel: 'silent',
  })
  await server.listen()
  origin = server.resolvedUrls!.local[0]
})
test.afterAll(async () => { await server?.close() })

async function loadFixture(page: Page, query: string) {
  await page.route('**/src/App.tsx*', route => route.fulfill({ contentType: 'text/javascript',
    body: "export { default } from '/tests/e2e/fixtures/context-menu.tsx'" }))
  await page.route('**/fixture.html*', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><div id="root"></div><script type="module" src="/src/main.tsx"></script>' }))
  await page.goto(origin + 'fixture.html' + query)
}

async function fixture(page: Page, query = '') {
  await loadFixture(page, query)
  const trigger = page.getByRole('button', { name: 'Trigger' })
  await trigger.focus()
  return trigger
}

const row = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true })
const menu = (page: Page, name = 'コンテキストメニュー') => page.getByRole('menu', { name, exact: true })
const box = async (locator: Locator) => (await locator.boundingBox())!

test('keyboard opens from the trigger, traverses nested menus, and restores focus one level at a time', async ({ page }) => {
  const trigger = await fixture(page)
  await trigger.press('F10')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(page.locator('#bubbled')).toHaveText('F10')
  await trigger.press('Control+Shift+F10')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await trigger.press('Shift+F10')
  await expect(page.locator('#bubbled')).toHaveText('Shift')
  const root = menu(page)
  const dest = row(page, 'Destinations')
  await expect(dest).toBeFocused()
  const triggerBox = await box(trigger)
  expect((await box(root)).x).toBeCloseTo(triggerBox.x)
  expect((await box(root)).y).toBeCloseTo(triggerBox.y + triggerBox.height)
  await expect(root.getByRole('separator')).toHaveCount(1)
  await expect(row(page, 'Empty')).toHaveCount(0)
  await expect(row(page, 'Unavailable')).toBeDisabled()

  await page.keyboard.press('ArrowDown')
  await expect(row(page, 'Rename')).toBeFocused()
  await page.keyboard.press('End')
  await expect(row(page, 'Archive')).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(dest).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await expect(row(page, 'Recent')).toBeFocused()
  expect(await dest.locator('..').getByRole('menu').getAttribute('id')).toBe(await dest.getAttribute('aria-controls'))
  await page.keyboard.press('Enter')
  await expect(row(page, 'Library A')).toBeFocused()
  await page.keyboard.press('ArrowUp')
  await expect(row(page, 'Library B')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(row(page, 'Recent')).toBeFocused()
  await expect(page.getByRole('menu')).toHaveCount(2)
  await page.keyboard.press('ArrowLeft')
  await expect(dest).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(trigger).toBeFocused()
  await expect(root).toHaveCount(0)

  await trigger.press('ContextMenu')
  await expect(dest).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Outside' })).toBeFocused()
  await expect(root).toHaveCount(0)
})

test('keeps nested focus across refreshed actions and invokes the latest action once', async ({ page }) => {
  const trigger = await fixture(page)
  await trigger.press('ContextMenu')
  await page.keyboard.press('Enter')
  const recent = row(page, 'Recent')
  await expect(recent).toBeFocused()
  await page.evaluate(() => window.dispatchEvent(new Event('refresh-menu')))
  await expect(row(page, 'New destination')).toBeVisible()
  await expect(recent).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowDown')
  await page.evaluate(() => window.dispatchEvent(new Event('refresh-menu')))
  await expect(page.locator('#result')).toHaveAttribute('data-revision', '2')
  await expect(row(page, 'Library B')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('#result')).toHaveText('Library B/2')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(trigger).toBeFocused()
})

test('pointer opens at viewport coordinates, flips when resized, and keeps the outside click target focused', async ({ page }) => {
  await page.setViewportSize({ width: 1050, height: 520 })
  const trigger = await fixture(page)
  await trigger.evaluate(button => Object.assign(button.parentElement!.style, { position: 'fixed', left: '382px', top: '488px', margin: '0' }))
  await page.mouse.click(390, 500, { button: 'right' })
  await expect(page.locator('#bubbled')).toBeEmpty()
  const root = menu(page)
  const dest = row(page, 'Destinations')
  const child = menu(page, 'Destinations')
  await expect(dest).toBeFocused()
  expect((await box(root)).x).toBe(390)
  const rootBox = await box(root)
  expect(rootBox.y + rootBox.height).toBeLessThanOrEqual(512)
  await dest.hover()
  await expect(child).toBeVisible()
  expect((await box(child)).x).toBeCloseTo(rootBox.x + rootBox.width)
  await page.setViewportSize({ width: 635, height: 440 })
  await expect.poll(async () => {
    const c = await box(child)
    return c.x + c.width - (await box(root)).x
  }).toBeCloseTo(0)
  const outside = page.getByRole('button', { name: 'Outside' })
  await outside.click()
  await expect(root).toHaveCount(0)
  await expect(outside).toBeFocused()
})

test('refreshing away the focused branch moves focus to an enabled item in its surviving parent', async ({ page }) => {
  const trigger = await fixture(page)
  await trigger.press('ContextMenu')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowRight')
  await expect(row(page, 'Library A')).toBeFocused()
  await page.evaluate(() => {
    for (let i = 0; i < 3; i++) window.dispatchEvent(new Event('refresh-menu'))
  })
  await expect(row(page, 'New destination')).toBeFocused()
  await expect(row(page, 'Recent')).toHaveCount(0)
  await page.keyboard.press('ArrowLeft')
  await expect(row(page, 'Destinations')).toBeFocused()
})

test('long scrolled lists anchor descendants outside their scrollport and follow visible owners', async ({ page }) => {
  await page.setViewportSize({ width: 970, height: 380 })
  const trigger = await fixture(page)
  const now = new Date()
  await page.clock.install({ time: now })
  await page.clock.pauseAt(new Date(now.getTime() + 1000))
  await trigger.press('ContextMenu')
  await page.keyboard.press('ArrowRight')
  const child = menu(page, 'Destinations')
  await page.keyboard.press('End')
  await expect(row(page, 'Location 39')).toBeFocused()
  await expect(row(page, 'Location 39')).toBeInViewport()
  await page.keyboard.press('Home')
  await expect(row(page, 'Recent')).toBeFocused()
  const more = row(page, 'More locations')
  await more.scrollIntoViewIfNeeded()
  expect(await child.evaluate(el => el.scrollTop)).toBeGreaterThan(0)
  await more.click()
  const leaf = row(page, 'Library C')
  await expect(leaf).toBeFocused()
  await expect(more.locator('..').getByRole('menu')).toContainText('Library C')
  const before = await box(leaf)
  expect(before.x).toBeGreaterThan((await box(child)).x + (await box(child)).width - 1)
  await child.evaluate(el => { el.scrollTop += 22 })
  await expect.poll(async () => (await box(leaf)).y).toBeCloseTo(before.y - 22)
  // Scrolling puts the next sibling under a stationary mouse. This isn't
  // a request to switch branches, even after the normal hover delay.
  await page.clock.runFor(500)
  await expect(leaf).toBeVisible()
  await leaf.click({ trial: true, timeout: 3000 })
  await child.evaluate(el => { el.scrollTop = 0 })
  await expect(menu(page, 'More locations')).toHaveCount(0)
  await expect(child).toBeVisible()
  expect(await child.evaluate(el => el.scrollTop)).toBe(0)
})

test('moving diagonally across a sibling keeps the intended child reachable', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 450 })
  const trigger = await fixture(page)
  const now = new Date()
  await page.clock.install({ time: now })
  await page.clock.pauseAt(new Date(now.getTime() + 1000))
  await trigger.press('ContextMenu')
  const dest = await box(row(page, 'Destinations'))
  const rename = await box(row(page, 'Rename'))
  const child = menu(page, 'Destinations')
  await page.mouse.move(dest.x + 5, dest.y + dest.height / 2)
  await page.clock.runFor(150)
  await expect(child).toBeVisible()
  await page.mouse.move(dest.x + dest.width * 0.55, rename.y + 2)
  // Longer than the normal sibling switching delay, shorter than the diagonal grace period.
  await page.clock.runFor(210)
  await expect(child).toBeVisible()
  await row(page, 'Location 3').click()
  await expect(page.locator('#result')).toHaveText('Location 3/0')
})

test('entirely empty definitions do not leave a focusable panel', async ({ page }) => {
  const trigger = await fixture(page, '?empty')
  await trigger.press('ContextMenu')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(trigger).toBeFocused()
})

test('dismissal from a nonfocusable reading area restores the previously focused control', async ({ page }) => {
  const trigger = await fixture(page)
  // A contextmenu event can arrive from a nonfocusable surface while a control retains focus.
  await page.getByText('Reading area').evaluate(area =>
    area.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 160, clientY: 56 })))
  await expect(row(page, 'Destinations')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(trigger).toBeFocused()
})

test('development inspection resolves coordinate layers and reports the latest displayed menu', async ({ page }) => {
  await loadFixture(page, '?layers')
  const parent = page.getByText('Layer parent')
  const child = page.getByText('Layer child')
  const input = page.getByRole('textbox', { name: 'Excluded input' })
  const focus = page.getByRole('button', { name: 'Keep focus' })
  const snapshotAt = async (location: Locator) => {
    const { x, y, width, height } = await box(location)
    return page.evaluate(([x, y]) => window.sousarcDebug!.contextMenuAt(x, y), [x + width / 2, y + height / 2])
  }
  const current = () => page.evaluate(() => window.sousarcDebug!.currentContextMenu())
  const action = (id: string, label: string, disabled = false) => ({ kind: 'action', id, label, disabled, danger: false })
  const structure = (base: string, ...extra: ReturnType<typeof action>[]) => ({ items: [
    action('base', base), { kind: 'separator' },
    { kind: 'submenu', id: 'tools', label: 'Tools', disabled: false, items: [action('read', 'Read'), ...extra] },
  ] })
  const expected = structure('Child action', action('write', 'Write pending', true))

  await focus.focus()
  await parent.evaluate(element => {
    const selection = window.getSelection()!
    selection.selectAllChildren(element)
  })
  expect(await snapshotAt(parent)).toEqual(structure('Parent action'))
  expect(await snapshotAt(child)).toEqual(expected)
  expect(await snapshotAt(input)).toBeNull()
  expect(await snapshotAt(focus)).toEqual(structure('Parent action'))
  expect(await page.evaluate(() => window.sousarcDebug!.contextMenuAt(0, -1))).toBeNull()
  expect(await page.evaluate(() => window.getSelection()!.toString())).toBe('Layer parent')
  await expect(focus).toBeFocused()
  await expect(input).toHaveValue('Unchanged')
  await expect(page.locator('#result')).toBeEmpty()
  expect(await current()).toBeNull()

  await child.click({ button: 'right' })
  await expect(row(page, 'Child action')).toBeFocused()
  expect(await current()).toEqual(expected)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowRight')
  await expect(row(page, 'Write pending')).toBeDisabled()
  await page.evaluate(() => window.dispatchEvent(new Event('refresh-menu')))
  await expect(row(page, 'Write')).toBeEnabled()
  await expect(row(page, 'Read')).toBeFocused()
  const updated = structure('Child action', action('write', 'Write'))
  expect(await current()).toEqual(updated)
  await row(page, 'Write').click()
  await expect(page.locator('#result')).toHaveText('Write')
  expect(await current()).toBeNull()
  expect(await snapshotAt(child)).toEqual(updated)
})
