import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test, type TestContext } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium, expect, firefox, type BrowserType, type Page } from '@playwright/test'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { createServer } from 'vite'
import { imageDeletedEvent, imageUrl } from '../src/images/types.ts'
import type { DocumentBody } from '../src/reader/types.ts'

const imageKey = '019b2a41-72c4-7000-8000-123456789abc'
const missingKey = '019b2a41-72c4-7000-8000-123456789abd'
const image = {
  type: 'image' as const, image_key: imageKey, viewer_enabled: true,
  alt: 'スプライトの全身図', element_description: '北方の個体。\n冬の姿。', thumbnail: { width: '320px', height: '14em' },
}
const body: DocumentBody = {
  schema_version: 9,
  'doc-root': {
    type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [
      { type: 'quote', children: [image] },
      { ...image, viewer_enabled: false, alt: '閲覧のみ', thumbnail: { width: '320px' } },
      { ...image, viewer_enabled: false, alt: '高さ指定', thumbnail: { height: '10em' } },
      { ...image, viewer_enabled: false, alt: '寸法指定なし', thumbnail: undefined },
      { ...image, image_key: missingKey, alt: '消えた画像', element_description: '残るキャプション' },
    ],
  },
}

test('a v9 document renders nested images, repeated references, and each reference’s display settings', async t => {
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom',
    server: { middlewareMode: true, ws: false },
  })
  t.after(() => server.close())
  const { DocumentContent } = await server.ssrLoadModule('/src/reader/DocumentContent.tsx') as
    typeof import('../src/reader/DocumentContent.tsx')
  const markup = renderToStaticMarkup(createElement(DocumentContent, { body, tabId: 1 }))
  assert.match(markup, /<blockquote><figure class="reader-image"><button [^>]+aria-haspopup="dialog"/)
  assert.match(markup, /alt="スプライトの全身図"[^>]+style="max-width:min\(100%, 320px\);max-height:14em"/)
  assert.match(markup, /<figure class="reader-image"><img[^>]+alt="閲覧のみ"[^>]+style="max-width:min\(100%, 320px\)"/)
  assert.match(markup, /<figure class="reader-image"><img[^>]+alt="高さ指定"[^>]+style="max-width:100%;max-height:10em"/)
  assert.match(markup, /<figcaption[^>]*>北方の個体。\n冬の姿。<\/figcaption>/)
  assert.equal(markup.split(`src="${imageUrl(imageKey)}"`).length - 1, 4)
})

async function viewerFixture(t: TestContext, engine: BrowserType) {
  const path = '/image-viewer-fixture'
  const module = 'image-viewer-fixture'
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom', logLevel: 'error',
    server: { host: '127.0.0.1', port: 0, ws: false },
    plugins: [{
      name: 'image-viewer-fixture',
      resolveId(id) { return id === module ? '\0' + module : undefined },
      load(id) {
        if (id !== '\0' + module) return
        return `
          import { createElement } from 'react'
          import { createRoot } from 'react-dom/client'
          import { DocumentContent } from '/src/reader/DocumentContent.tsx'
          window.addEventListener('pointerdown', event => { document.body.dataset.pointerId = event.pointerId }, true)
          const record = event => {
            if (event.target.closest('dialog')) document.body.dataset.leakedViewerEvent = event.type
          }
          createRoot(document.querySelector('main')).render(createElement('div', {
            onContextMenu: record, onKeyDown: record, onMouseDown: record,
          }, createElement(DocumentContent, { body: ${JSON.stringify(body)}, tabId: 1 })))
        `
      },
      configureServer(vite) {
        vite.middlewares.use((request, response, next) => {
          if (request.url !== path) return next()
          response.setHeader('Content-Type', 'text/html; charset=utf-8')
          response.end(`<!doctype html><html lang="ja"><head><meta charset="utf-8">
            <style>main { width: min(420px, 100%); } .reader-content { font-size: 16px; }</style></head>
            <body><button>背景</button><main></main><script type="module" src="/@id/${module}"></script></body></html>`)
        })
      },
    }],
  })
  t.after(() => server.close())
  await server.listen()
  const browser = await engine.launch({ executablePath: engine.executablePath() })
  t.after(() => browser.close())

  return async function mount() {
    const page = await browser.newPage({ viewport: { width: 1024, height: 768 } })
    await page.route('**/api/v1/images/*', route => route.request().url().endsWith(imageKey)
      ? route.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="600"><rect width="1200" height="600" fill="navy"/></svg>' })
      : route.fulfill({ status: 404 }))
    await page.goto(new URL(path, server.resolvedUrls!.local[0]).href)
    const trigger = page.getByRole('button', { name: `画像ビューワを開く（${image.alt}）` })
    await expect(trigger).toBeVisible()
    return { page, trigger, dialog: page.getByRole('dialog', { name: '画像ビューワ' }) }
  }
}

test('image viewer interactions in an isolated document', {
  skip: existsSync(chromium.executablePath()) ? false : 'Playwright Chromium is not installed',
}, async t => {
  const mount = await viewerFixture(t, chromium)

  await t.test('display dimensions, load failure, native modal focus, and Space and Enter activation', async subtest => {
    const { page, trigger, dialog } = await mount()
    subtest.after(() => page.close())
    await expect(page.locator('.reader-image__fallback')).toHaveText('消えた画像')
    await expect(page.getByText('残るキャプション')).toBeVisible()
    await expect(page.getByRole('button', { name: /消えた画像/ })).toHaveCount(0)
    await expect(page.getByAltText('閲覧のみ')).toHaveCSS('width', '320px')
    await expect(page.getByAltText('閲覧のみ')).toHaveCSS('height', '160px')
    await expect(page.getByAltText('高さ指定')).toHaveCSS('width', '320px')
    await expect(page.getByAltText('寸法指定なし')).toHaveCSS('width', '420px')
    await expect(page.getByAltText('寸法指定なし')).toHaveCSS('height', '210px')
    const thumbnail = trigger.getByRole('img')
    await expect(thumbnail).toHaveCSS('object-fit', 'contain')
    await expect(thumbnail).toHaveCSS('width', '320px')
    await expect(thumbnail).toHaveCSS('height', '160px')
    await trigger.press('Space')
    await expect(dialog).toBeVisible()
    await expect(dialog.getByText(image.element_description)).toBeVisible()
    assert.equal(await dialog.evaluate(element => element.matches(':modal')), true)
    await page.getByRole('button', { name: '背景' }).evaluate(button => button.focus())
    await expect(dialog.getByRole('region', { name: '画像の表示領域' })).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(dialog).toHaveCount(0)
    await expect(trigger).toBeFocused()
    await trigger.press('Enter')
    await dialog.getByRole('button', { name: '閉じる' }).click()
    await expect(trigger).toBeFocused()
  })

  await t.test('mouse and keyboard zoom, captured panning without a click, and responsive fitting', async subtest => {
    const { page, trigger, dialog } = await mount()
    subtest.after(() => page.close())
    await trigger.click()
    const stage = dialog.getByRole('region', { name: '画像の表示領域' })
    const original = stage.getByAltText(image.alt)
    const fit = dialog.getByRole('button', { name: 'ウィンドウに合わせる' })
    const percent = dialog.getByLabel('倍率')
    await expect(original).toBeVisible()
    const fitWidth = (await original.boundingBox())!.width
    const stageBox = (await stage.boundingBox())!
    assert.ok(fitWidth <= stageBox.width && fitWidth / 2 <= stageBox.height)
    await fit.click()
    await dialog.getByRole('button', { name: '原寸' }).click()
    await expect(percent).toHaveText('100%')
    await expect(original).toHaveCSS('width', '1200px')
    await dialog.getByRole('button', { name: '拡大' }).click()
    await expect(percent).toHaveText('125%')
    await dialog.getByRole('button', { name: '縮小' }).click()
    await expect(percent).toHaveText('100%')
    const centre = { x: stageBox.x + stageBox.width / 2, y: stageBox.y + stageBox.height / 2 }
    await page.mouse.click(centre.x, centre.y)
    await expect(percent).toHaveText('125%')
    await page.mouse.click(centre.x, centre.y, { button: 'right' })
    await expect(percent).toHaveText('100%')
    await stage.press('Shift+F10')
    await expect(page.locator('body')).not.toHaveAttribute('data-leaked-viewer-event')
    await page.mouse.move(centre.x + 70, centre.y)
    await page.mouse.wheel(0, -100)
    await expect(percent).toHaveText('125%')
    const zoomed = (await original.boundingBox())!
    assert.equal(zoomed.x + zoomed.width / 2, centre.x - 17.5)
    await page.mouse.wheel(0, 100)
    await expect(percent).toHaveText('100%')

    const before = (await original.boundingBox())!
    await page.mouse.move(centre.x, centre.y)
    await page.mouse.down()
    await page.mouse.move(stageBox.x + stageBox.width + 10, centre.y, { steps: 6 })
    await page.mouse.move(centre.x + 74, centre.y, { steps: 6 })
    await page.mouse.up()
    assert.notEqual((await original.boundingBox())!.x, before.x)
    await expect(percent).toHaveText('100%')
    await stage.press('1')
    await stage.press('ArrowRight')
    assert.equal((await original.boundingBox())!.x, before.x + 40)
    await stage.press('+')
    await expect(percent).toHaveText('125%')
    await stage.press('-')
    await expect(percent).toHaveText('100%')
    await stage.press('0')
    await expect.poll(async () => (await original.boundingBox())!.width).toBe(fitWidth)
    await stage.press('1')
    await page.mouse.click(centre.x, centre.y, { button: 'middle' })
    await expect.poll(async () => (await original.boundingBox())!.width).toBe(fitWidth)

    const frame = (await dialog.boundingBox())!
    await resizeDialog(page, frame.x + frame.width - 3, frame.y + frame.height - 3, -175, -115)
    await expect.poll(async () => (await dialog.boundingBox())!.width).toBeLessThan(frame.width)
    await expect.poll(async () => (await original.boundingBox())!.width).toBeLessThan(fitWidth)
    await page.setViewportSize({ width: 320, height: 340 })
    await expect.poll(async () => (await dialog.boundingBox())!.width).toBeLessThanOrEqual(304)
    await expect(fit).toBeVisible()
    await expect(dialog.getByRole('button', { name: '閉じる' })).toBeVisible()
  })

  await t.test('deletion closes an open viewer and preserves each reference’s own text', async subtest => {
    const { page, trigger, dialog } = await mount()
    subtest.after(() => page.close())
    await trigger.click()
    await expect(dialog).toBeVisible()
    await page.evaluate(({ name, detail }) => window.dispatchEvent(new CustomEvent(name, { detail })),
      { name: imageDeletedEvent, detail: missingKey })
    await expect(dialog).toBeVisible()
    const stage = dialog.getByRole('region', { name: '画像の表示領域' })
    await expect(stage.getByAltText(image.alt)).toBeVisible()
    const bounds = (await stage.boundingBox())!
    await page.mouse.move(bounds.x + 30, bounds.y + 30)
    await page.mouse.down()
    await page.mouse.move(bounds.x + 60, bounds.y + 40)
    await expect(stage).toHaveCSS('cursor', 'grabbing')
    await page.evaluate(({ name, detail }) => window.dispatchEvent(new CustomEvent(name, { detail })),
      { name: imageDeletedEvent, detail: imageKey })
    await expect(dialog).toHaveCount(0)
    await page.mouse.up()
    await expect(page.locator('.reader-image__fallback')).toHaveText([image.alt, '閲覧のみ', '高さ指定', '寸法指定なし', '消えた画像'])
    await expect(page.locator('figcaption').filter({ hasText: '北方の個体。' })).toHaveCount(4)
  })
})

async function dropReleaseNotifications(page: Page) {
  await page.evaluate(() => {
    for (const type of ['pointerup', 'lostpointercapture']) {
      window.addEventListener(type, e => e.stopImmediatePropagation(), { capture: true, once: true })
    }
  })
  await page.mouse.up()
}

for (const engine of [firefox, chromium]) {
  test(`image viewer interruption and recovery in ${engine.name()}`, {
    skip: existsSync(engine.executablePath()) ? false : `Playwright ${engine.name()} is not installed`,
  }, async t => {
    const mount = await viewerFixture(t, engine)
    for (const cause of ['Escape while pressed', 'Escape while dragging', 'backdrop click after missed release',
      'hover after missed release', 'Tab', 'injected window blur', 'hidden document', 'pagehide',
      'injected pointercancel', 'capture loss', 'wheel', 'zoom key', 'left and right buttons']) {
      await t.test(cause, async subtest => {
        const { page, trigger, dialog } = await mount()
        subtest.after(() => page.close())
        await trigger.click()
        const stage = dialog.getByRole('region', { name: '画像の表示領域' })
        const original = stage.getByAltText(image.alt)
        await expect(original).toBeVisible()
        const view = async () => {
          const { x, y, width, height } = (await original.boundingBox())!
          return { x: Math.round(x + width / 2), y: Math.round(y + height / 2),
            width: Math.round(width), height: Math.round(height) }
        }
        const fit = await view()
        const area = (await stage.boundingBox())!
        const x = Math.round(area.x + area.width / 2), y = Math.round(area.y + area.height / 2)
        const { mouse, keyboard } = page
        for (let i = 0; i < 3; i++) await mouse.click(x, y)
        await expect.poll(async () => (await view()).width).toBe(Math.round(fit.width * 1.25 ** 3))
        let expected = await view()
        assert.ok(expected.width > area.width && expected.height > area.height)

        const pressed = cause === 'Escape while pressed'
        const captured = () => stage.evaluate(el => el.hasPointerCapture(Number(document.body.dataset.pointerId)))
        await mouse.down()
        assert.equal(await captured(), true)
        if (!pressed) {
          await mouse.move(x + 24, y + 16)
          expected = { ...expected, x: expected.x + 24, y: expected.y + 16 }
          await expect.poll(view).toEqual(expected)
        }
        let released = false
        switch (cause) {
          case 'Escape while pressed':
          case 'Escape while dragging':
            await keyboard.press('Escape')
            break
          case 'backdrop click after missed release':
          case 'hover after missed release':
            await dropReleaseNotifications(page)
            released = true
            await expect(stage).toHaveCSS('cursor', 'grabbing')
            if (cause === 'backdrop click after missed release') await mouse.click(2, 2)
            else await mouse.move(x + 60, y + 40)
            break
          case 'Tab':
            await keyboard.press('Tab')
            await expect(stage).not.toBeFocused()
            break
          case 'injected window blur':
            await page.evaluate(() => window.dispatchEvent(new Event('blur')))
            break
          case 'hidden document':
            await page.evaluate(() => {
              Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'hidden' })
              document.dispatchEvent(new Event('visibilitychange'))
              Reflect.deleteProperty(document, 'visibilityState')
            })
            break
          case 'pagehide':
            await page.evaluate(() => window.dispatchEvent(new Event('pagehide')))
            break
          case 'injected pointercancel':
            await stage.evaluate(el => el.dispatchEvent(new PointerEvent('pointercancel', {
              bubbles: true, pointerId: Number(document.body.dataset.pointerId), pointerType: 'mouse', isPrimary: true,
            })))
            break
          case 'capture loss':
            await stage.evaluate(el => el.releasePointerCapture(Number(document.body.dataset.pointerId)))
            await mouse.move(x + 48, y + 32)
            break
          case 'wheel':
          case 'zoom key':
            if (cause === 'wheel') await mouse.wheel(0, -100)
            else await keyboard.press('=')
            await expect.poll(async () => (await view()).width).toBe(Math.round(fit.width * 1.25 ** 4))
            expected = await view()
            break
          case 'left and right buttons':
            await mouse.down({ button: 'right' })
            await mouse.move(x + 40, y + 30)
            await mouse.up({ button: 'right' })
            break
        }
        assert.equal(await captured(), false)
        await expect(stage).toHaveCSS('cursor', 'grab')
        if (!released) {
          if (!pressed) await mouse.move(x + 60, y + 40)
          await mouse.up()
        }
        assert.ok(await dialog.isVisible())
        assert.deepEqual(await view(), expected)

        await mouse.move(x, y)
        await mouse.down()
        await mouse.move(x - 32, y - 20)
        await mouse.up()
        await expect.poll(view).toEqual({ ...expected, x: expected.x - 32, y: expected.y - 20 })
        await keyboard.press('Escape')
        await expect(dialog).toHaveCount(0)
      })
    }

    await t.test('failed capture and a missed release cannot block the next press', async subtest => {
      const { page, trigger, dialog } = await mount()
      subtest.after(() => page.close())
      const errors: Error[] = []
      page.on('pageerror', error => errors.push(error))
      await trigger.click()
      const stage = dialog.getByRole('region', { name: '画像の表示領域' })
      const original = stage.getByAltText(image.alt)
      await expect(original).toBeVisible()
      await stage.press('1')
      await expect(original).toHaveCSS('width', '1200px')
      const before = (await original.boundingBox())!
      const x = Math.round(before.x + before.width / 2), y = Math.round(before.y + before.height / 2)
      // A disappearing pointer can cause either an exception or a silent failure.
      await stage.evaluate(el => {
        let first = true
        el.setPointerCapture = () => {
          if (first) {
            first = false
            throw new DOMException('Pointer ended', 'NotFoundError')
          }
          Reflect.deleteProperty(el, 'setPointerCapture')
        }
      })
      const { mouse } = page
      await mouse.click(x, y)
      await mouse.click(x, y)
      assert.deepEqual(await original.boundingBox(), before)
      await mouse.down()
      await mouse.move(x + 20, y)
      await expect(stage).toHaveCSS('cursor', 'grabbing')
      await dropReleaseNotifications(page)
      await expect(stage).toHaveCSS('cursor', 'grabbing')
      // The next press reuses the mouse ID without a preceding hover.
      await mouse.down()
      await expect(stage).toHaveCSS('cursor', 'grab')
      await stage.evaluate(el => el.dispatchEvent(new PointerEvent('lostpointercapture', {
        bubbles: true, pointerId: Number(document.body.dataset.pointerId),
      })))
      await mouse.move(x - 30, y)
      await mouse.up()
      await expect.poll(() => original.boundingBox()).toEqual({ ...before, x: before.x - 30 })
      assert.deepEqual(errors, [])
    })
  })
}

async function resizeDialog(page: Page, x: number, y: number, dx: number, dy: number) {
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + dx, y + dy, { steps: 10 })
  await page.mouse.up()
}
