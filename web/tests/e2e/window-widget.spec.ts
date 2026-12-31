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

async function fixture(page: Page) {
  await page.route('**/fixture.html', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1"><meta charset="utf-8"><div id="root"></div><script type="module" src="/tests/e2e/fixtures/window-widget.tsx"></script>' }))
  await page.goto(origin + 'fixture.html')
}

const box = async (locator: Locator) => (await locator.boundingBox())!
const layer = (locator: Locator) => locator.evaluate(element => Number(getComputedStyle(element).zIndex))

async function openFloating(page: Page) {
  const opener = page.getByRole('button', { name: 'Open floating' })
  await opener.focus()
  await opener.click()
  return page.getByRole('dialog', { name: 'Floating', exact: true })
}

test('the floating portal leaves the background editable and keeps Escape local', async ({ page }) => {
  await fixture(page)
  const floating = await openFloating(page)
  await expect(floating).toHaveClass(/test-floating/)
  await expect(floating.getByRole('heading')).toBeFocused()
  expect(await floating.evaluate(element => element.parentElement === document.body)).toBe(true)
  const background = page.getByRole('textbox', { name: 'Background editor' })
  await background.click()
  await page.keyboard.type('background edit')
  await page.keyboard.press('Escape')
  await expect(background).toHaveValue('background edit')
  await expect(background).toBeFocused()
  await expect(floating.getByRole('button', { name: 'Floating action' })).toBeVisible()

  await floating.getByRole('button', { name: '閉じる' }).click()
  await expect(floating).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Open floating' })).toBeFocused()
  await expect(page.getByLabel('Close calls')).toHaveText('1')
})

test('only the knob moves the window, with mouse capture, arrow movement and viewport clamping', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 640 })
  await fixture(page)
  const floating = await openFloating(page)
  const title = floating.getByRole('heading')
  const knob = floating.getByRole('button', { name: 'ウィンドウを移動' })
  const initial = await box(floating)
  expect(initial.x + initial.width / 2).toBeCloseTo(500, 0)
  expect(initial.y + initial.height / 2).toBeCloseTo(320, 0)

  await page.keyboard.press('Tab')
  await expect(knob).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowUp')
  const keyboardMoved = await box(floating)
  expect(keyboardMoved.x).toBeCloseTo(initial.x - 12)
  expect(keyboardMoved.y).toBeCloseTo(initial.y - 12)

  const heading = await box(title)
  await page.mouse.move(heading.x + 20, heading.y + 10)
  await page.mouse.down()
  await page.mouse.move(heading.x + 70, heading.y + 50)
  await page.mouse.up()
  expect(await box(floating)).toEqual(keyboardMoved)

  const handle = await box(knob)
  await page.mouse.move(handle.x + 10, handle.y + 10)
  await page.mouse.down()
  await page.mouse.move(990, 630)
  await page.mouse.up()
  const moved = await box(floating)
  expect(moved.x + moved.width).toBeCloseTo(992, 0)
  expect(moved.y + moved.height).toBeCloseTo(632, 0)

  await page.setViewportSize({ width: 390, height: 400 })
  await expect.poll(async () => {
    const frame = await box(floating)
    return Math.round(frame.x + frame.width)
  }).toBe(382)
  const resized = await box(floating)
  expect(resized.y + resized.height).toBeLessThanOrEqual(392)
  await floating.getByRole('button', { name: 'Expand body' }).click()
  await floating.getByText('End of body').scrollIntoViewIfNeeded()
  await expect.poll(() => floating.locator('.window-widget__body').evaluate(element => element.scrollTop)).toBeGreaterThan(0)
  await expect(title).toBeInViewport()
  await expect(floating.getByRole('button', { name: 'Floating action' })).toBeInViewport()
})

test('touch dragging continues beyond the knob and releases on touch end', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'Uses Chromium touch event input')
  await page.setViewportSize({ width: 900, height: 600 })
  await fixture(page)
  const floating = await openFloating(page)
  const knob = floating.getByRole('button', { name: 'ウィンドウを移動' })
  const initial = await box(floating)
  const handle = await box(knob)
  const session = await page.context().newCDPSession(page)
  const x = handle.x + 10, y = handle.y + 10
  await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
  await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x + 80, y: y + 60 }] })
  await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  expect((await box(floating)).x).toBeCloseTo(initial.x + 80, 0)
  expect((await box(floating)).y).toBeCloseTo(initial.y + 60, 0)
  await knob.press('ArrowLeft')
  expect((await box(floating)).x).toBeCloseTo(initial.x + 68, 0)
})

test('a stacked floating window raises on focus and a portaled reader menu owns its Escape', async ({ page }) => {
  await fixture(page)
  const first = await openFloating(page)
  const opener = first.getByRole('button', { name: 'Open another' })
  await opener.click()
  const second = page.getByRole('dialog', { name: 'Second' })
  const menuTrigger = second.getByRole('button', { name: 'Open menu' })
  await expect(second.getByRole('heading')).toBeFocused()
  expect(await layer(second)).toBeGreaterThan(await layer(first))
  await first.getByRole('textbox', { name: 'Window editor' }).focus()
  expect(await layer(first)).toBeGreaterThan(await layer(second))
  await menuTrigger.press('Shift+F10')
  const menu = page.getByRole('menu')
  await expect(menu.getByRole('menuitem')).toBeFocused()
  expect(await layer(menu)).toBeGreaterThan(await layer(second))
  await page.keyboard.press('Escape')
  await expect(menu).toHaveCount(0)
  await expect(menuTrigger).toBeFocused()
  await expect(second).toBeVisible()
  await expect(page.getByLabel('Close calls')).toHaveText('0')
  await page.keyboard.press('Escape')
  await expect(second).toHaveCount(0)
  await expect(opener).toBeFocused()
  await expect(first).toBeVisible()
})

test('native modals contain focus and honor autofocus, disabled dismissal and the return target', async ({ page }) => {
  await fixture(page)
  const opener = page.getByRole('button', { name: 'Open modal' })
  await opener.focus()
  await opener.click()
  const modal = page.getByRole('dialog', { name: 'Modal', exact: true })
  const close = modal.getByRole('button', { name: '閉じる' })
  const titleField = modal.getByRole('textbox', { name: 'Title input' })
  const background = page.getByRole('textbox', { name: 'Background editor', includeHidden: true })
  await expect(titleField).toBeFocused()
  expect(await modal.evaluate(element => element.matches(':modal'))).toBe(true)
  await expect(modal.getByRole('button', { name: 'ウィンドウを移動' })).toHaveCount(0)
  await background.evaluate(element => (element as HTMLInputElement).focus())
  await expect(titleField).toBeFocused()

  const busy = modal.getByRole('button', { name: 'Toggle busy' })
  await busy.click()
  await expect(close).toBeDisabled()
  await close.evaluate(element => (element as HTMLButtonElement).click())
  await page.keyboard.press('Escape')
  await expect(modal).toBeVisible()
  await expect(page.locator('output')).toHaveText('0')
  await busy.click()
  await page.keyboard.press('Escape')
  await expect(modal).toHaveCount(0)
  await expect(background).toBeFocused()
  await expect(page.getByLabel('Close calls')).toHaveText('1')
})

test('Escape from a nested native modal closes the top dialog and restores the parent control', async ({ page }) => {
  await fixture(page)
  await page.getByRole('button', { name: 'Open modal' }).click()
  const modal = page.getByRole('dialog', { name: 'Modal', exact: true })
  const opener = modal.getByRole('button', { name: 'Open child modal' })
  await opener.focus()
  await opener.click()
  const child = page.getByRole('dialog', { name: 'Child modal' })
  await expect(child.getByRole('heading')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(child).toHaveCount(0)
  await expect(opener).toBeFocused()
  await expect(modal).toBeVisible()
  await expect(page.locator('output')).toHaveText('1')
})
