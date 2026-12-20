import { expect, type Locator, type Page } from '@playwright/test'
import { imageUrl, type AccountImage, type ImageList, type ImageSettings } from '../../src/images/types.ts'
import { button, chooseAccountAction } from './auth-helpers.ts'
import {
  article, book, confirmPage, editPath, form, openChildPageDialog, owner, pageTitle, register, snapshot, test,
} from './editor-library.ts'
import { startHarness } from './harness.ts'

// Chromium's virtual passkeys create real local accounts. Keep recovery codes out of artifacts.
test.use({
  browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off',
  viewport: { width: 1120, height: 720 },
})

const imagesPath = '/api/v1/images'
const filename = 'moon.png'
const displayName = '月面の標本'
const description = '画像管理に保存した説明'
const alt = 'クレーターが見える月面'
const caption = '観察に使用した月面の標本。'
const title = '月面の観察記録'
const dimensions = { width: 1280, height: 960 }
// A repeatable, asymmetric test pattern makes offsets and image stretching
// visible in screenshots, including the drag and fit checks.
async function moonSample(page: Page) {
  const data = await page.evaluate(({ width, height }) => {
    const canvas = document.createElement('canvas')
    canvas.width = width
    canvas.height = height
    const ctx = canvas.getContext('2d')!
    ctx.fillStyle = '#101b30'
    ctx.fillRect(0, 0, width, height)
    let seed = 42
    const random = () => (seed = seed * 16807 % 2147483647) / 2147483647
    function circle(x: number, y: number, r: number, fill: string | CanvasGradient) {
      ctx.beginPath()
      ctx.arc(x, y, r, 0, Math.PI * 2)
      ctx.fillStyle = fill
      ctx.fill()
    }
    for (let i = 0; i < 600; i++) circle(random() * width, random() * height, 0.5 + random() ** 4 * 2.5, '#d4eaff')
    const sphere = ctx.createRadialGradient(480, 340, 60, 580, 440, 420)
    sphere.addColorStop(0, '#fffbe8')
    sphere.addColorStop(0.65, '#c5d4dc')
    sphere.addColorStop(1, '#526784')
    circle(640, 480, 356, sphere)
    ctx.clip()
    for (let i = 0; i < 180; i++) {
      const x = 280 + random() * 720
      const y = 120 + random() * 720
      const r = 3 + 46 * random() ** 5
      circle(x, y + r * 0.18, r, '#ffffff32')
      circle(x, y, r, '#4357772a')
    }
    return canvas.toDataURL().split(',')[1]
  }, dimensions)
  return Buffer.from(data, 'base64')
}

const dialog = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true })
const get = (page: Page, path: string) => page.request.get(new URL(path, page.url()).href)

async function postFrom(control: Locator, path: string) {
  const url = new URL(path, control.page().url()).href
  const [response] = await Promise.all([
    control.page().waitForResponse(response => response.url() === url && response.request().method() === 'POST'),
    control.click(),
  ])
  return response
}

async function openManager(page: Page) {
  await chooseAccountAction(page, '画像管理')
  const manager = dialog(page, '画像管理')
  await expect(manager).toBeVisible()
  return manager
}

async function upload(page: Page, png: Buffer): Promise<AccountImage> {
  const manager = await openManager(page)
  await button(manager, '画像をアップロード').click()
  const uploader = manager.getByRole('region', { name: '画像アップロード', exact: true })
  await uploader.getByLabel('画像ファイルを選択', { exact: true }).setInputFiles({
    name: filename, mimeType: 'image/png', buffer: png,
  })
  const pending = uploader.getByRole('form', { name: filename, exact: true })
  await pending.getByLabel('画像 ID', { exact: true }).fill('moon-sample')
  await pending.getByLabel(/^画像名/).fill(displayName)
  await pending.getByLabel(/^説明/).fill(description)
  await manager.screenshot({ path: test.info().outputPath('upload.png') })
  const response = await postFrom(button(pending, 'アップロード'), imagesPath)
  expect(response.ok(), `画像の登録 HTTP ${response.status()}`).toBe(true)
  const image: AccountImage = await response.json()
  expect(image).toMatchObject({
    id: 'moon-sample', display_name: displayName, description, media_type: 'image/png',
    size_bytes: png.byteLength, ...dimensions,
  })
  expect(image.key).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i)
  expect(image.revision).toBeTruthy()
  await expect(uploader.getByText(displayName, { exact: true })).toBeVisible()
  await expect(uploader.getByRole('status')).toHaveText('アップロードしました。')
  await button(manager, '閉じる').click()
  return image
}

async function openPicker(page: Page) {
  const editor = form(page)
  await editor.getByRole('textbox', { name: '本文', exact: true }).locator('p').first().click()
  await editor.getByRole('tab', { name: '挿入', exact: true }).click()
  await button(editor.getByRole('toolbar', { name: '本文の書式', exact: true }), '画像').click()

  return dialog(page, '画像の選択')
}

async function insert(page: Page, image: AccountImage): Promise<ImageSettings> {
  const picker = await openPicker(page)
  const catalog = picker.getByRole('list', { name: '登録済み画像', exact: true })
  await catalog.getByRole('button', { name: displayName }).click()
  await picker.screenshot({ path: test.info().outputPath('picker.png') })
  await button(picker, '選択').click()
  const settings = dialog(page, '画像の設定')
  await expect(settings.getByRole('radio', { name: 'インライン画像', exact: true })).toBeChecked()
  await settings.getByRole('radio', { name: 'ブロック画像', exact: true }).check()
  const altField = settings.getByRole('textbox', { name: 'Alt', exact: true })
  await expect(altField).toHaveValue(displayName)
  await altField.fill(alt)
  await settings.getByRole('textbox', { name: '画像要素の説明', exact: true }).fill(caption)
  await expect(settings.getByRole('checkbox', { name: 'ビューワを利用' })).toBeChecked()
  await settings.getByRole('checkbox', { name: 'サムネイルを利用' }).check()
  await settings.getByLabel('幅', { exact: true }).fill('120px')
  await settings.screenshot({ path: test.info().outputPath('settings.png') })
  await button(settings, '挿入').click()
  await expect(settings).toBeHidden()
  return { image_key: image.key, viewer_enabled: true, alt, element_description: caption, thumbnail: { width: '120px' } }
}

async function exerciseViewer(page: Page, thumbnail: Locator) {
  const viewer = dialog(page, '画像ビューワ')
  const original = viewer.getByRole('img', { name: alt, exact: true })
  const percentage = viewer.getByRole('status', { name: '倍率', exact: true })
  const stage = viewer.getByRole('region', { name: '画像の表示領域', exact: true })
  const zoom = async () => Number.parseFloat(await percentage.innerText())
  const reader = article(page, title)
  const trigger = reader.getByRole('button', { name: `画像ビューワを開く（${alt}）`, exact: true })

  await test.step('サムネイルの範囲だけが装飾のない拡大ボタンになる', async () => {
    const edges = (locator: Locator) => locator.evaluate(el => {
      const { top, right, bottom, left } = el.getBoundingClientRect()
      return { top, right, bottom, left }
    })
    await thumbnail.scrollIntoViewIfNeeded()
    await page.mouse.move(0, 0)
    for (const hover of [false, true]) {
      if (hover) await thumbnail.hover()
      const image = await edges(thumbnail)
      const bounds = await edges(trigger)
      for (const edge of ['top', 'right', 'bottom', 'left'] as const) {
        expect(Math.abs(bounds[edge] - image[edge]), edge).toBeLessThanOrEqual(1)
      }
      await expect(trigger).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
      await expect(trigger).toHaveCSS('background-image', 'none')
      await expect(trigger).toHaveCSS('border-width', '0px')
      await expect(trigger).toHaveCSS('border-radius', '0px')
      await expect(trigger).toHaveCSS('padding', '0px')
      await expect(trigger).toHaveCSS('margin', '0px')
      await expect(trigger).toHaveCSS('filter', 'none')
      await expect(trigger).toHaveCSS('cursor', 'zoom-in')
    }

    const image = await edges(thumbnail)
    const gap = (await edges(reader)).right - image.right
    expect(gap, '画像右側のクリック用の余白').toBeGreaterThan(4)
    await page.mouse.click(image.right + Math.min(8, gap / 2), (image.top + image.bottom) / 2)
    await expect(viewer).toBeHidden()
  })

  await thumbnail.click()
  await expect(viewer).toBeVisible()
  await expect(viewer.getByText(caption, { exact: true })).toBeVisible()
  await expect(original).toHaveJSProperty('naturalWidth', dimensions.width)
  await expect(percentage).toHaveText(/^\d+(?:\.\d+)?%$/)
  await expect.poll(zoom).toBeLessThan(100)
  const fit = await zoom()
  await viewer.screenshot({ path: test.info().outputPath('viewer.png') })
  const fitPosition = (await original.boundingBox())!

  await button(viewer, '原寸').click()
  await expect.poll(zoom).toBe(100)
  await button(viewer, 'ウィンドウに合わせる').click()
  await expect.poll(zoom).toBe(fit)
  await button(viewer, '原寸').click()
  await expect.poll(zoom).toBe(100)
  await button(viewer, '拡大').click()
  await expect.poll(zoom).toBeGreaterThan(100)
  const enlarged = await zoom()
  await button(viewer, '縮小').click()
  await expect.poll(zoom).toBeLessThan(enlarged)

  await button(viewer, '原寸').click()
  await stage.click()
  await expect.poll(zoom).toBeGreaterThan(100)
  const leftClickZoom = await zoom()
  await stage.click({ button: 'right' })
  await expect.poll(zoom).toBeLessThan(leftClickZoom)

  await stage.hover()
  const beforeWheel = await zoom()
  await page.mouse.wheel(0, -120)
  await expect.poll(zoom).toBeGreaterThan(beforeWheel)
  const wheelZoom = await zoom()
  await page.mouse.wheel(0, 120)
  await expect.poll(zoom).toBeLessThan(wheelZoom)

  await button(viewer, '原寸').click()
  const beforeDrag = (await original.boundingBox())!
  const stageBox = (await stage.boundingBox())!
  const x = stageBox.x + stageBox.width / 2
  const y = stageBox.y + stageBox.height / 2
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + 64, y + 36, { steps: 8 })
  await page.mouse.up()
  await expect.poll(async () => (await original.boundingBox())!.x - beforeDrag.x).toBeGreaterThan(20)
  await expect.poll(async () => (await original.boundingBox())!.y - beforeDrag.y).toBeGreaterThan(20)
  await expect.poll(zoom).toBe(100)

  await stage.click({ button: 'middle' })
  await expect.poll(zoom).toBe(fit)
  await expect.poll(async () => Math.abs((await original.boundingBox())!.x - fitPosition.x)).toBeLessThan(1)
  await expect.poll(async () => Math.abs((await original.boundingBox())!.y - fitPosition.y)).toBeLessThan(1)
  await page.keyboard.press('Escape')
  await expect(viewer).toBeHidden()
  await expect(trigger).toBeFocused()

  for (const key of ['Enter', 'Space']) {
    await trigger.press(key)
    await expect(viewer).toBeVisible()
    await button(viewer, '閉じる').click()
    await expect(viewer).toBeHidden()
  }
}

for (const storage of ['local', 's3'] as const) {
  test.describe(storage, () => {
    test.skip(storage === 's3' && !process.env.SOUSARC_TEST_S3_ENDPOINT, 'SOUSARC_TEST_S3_ENDPOINT を設定した場合に実行')

    test('本人の画像を登録・保存・閲覧し、他人への配信を拒否して、削除後も Alt を表示する', async ({ browser, page }, info) => {
      const backend = info.project.name as Parameters<typeof startHarness>[0]
      const harness = await startHarness(backend, { emailDelivery: false, imageStorage: storage })
      try {
        await register(page, harness.url, owner)
        await harness.seed(owner)
        await page.reload()
        await expect(article(page, book.title)).toHaveAttribute('aria-busy', 'false')

        const png = await moonSample(page)
        const image = await test.step('アカウントの画像管理から PNG を登録する', () => upload(page, png))
        const path = imageUrl(image.key)
        const reader = article(page, title)
        const thumbnail = reader.getByRole('img', { name: alt, exact: true })

        const { entry } = await test.step('画像ブロックを挿入し、保存した v10 の本文を再読み込みする', async () => {
          const create = await openChildPageDialog(page)
          await pageTitle(create).fill(title)
          const created = await confirmPage(page, title)
          const settings = await insert(page, image)
          const save = button(form(page), '保存')
          expect((await postFrom(save, editPath(created.entry.key))).status()).toBe(200)
          await expect(save).toBeDisabled()
          const stored = await snapshot(page, created.entry.key)
          expect(stored.body?.schema_version).toBe(10)
          expect(stored.body?.['doc-root'].children).toContainEqual(
            expect.objectContaining({ type: 'image', key: expect.stringMatching(/^[A-Za-z0-9_-]{11}$/), ...settings }),
          )

          await button(form(page), '閲覧に戻る').click()
          await page.reload()
          await expect(reader).toHaveAttribute('aria-busy', 'false')
          await expect(reader.locator('figure.reader-image').getByRole('img', { name: alt, exact: true })).toBeVisible()
          await expect(thumbnail).toHaveAttribute('src', path)
          await expect(thumbnail).toHaveJSProperty('naturalWidth', dimensions.width)
          await expect(thumbnail).toHaveJSProperty('complete', true)
          await expect(thumbnail).toHaveCSS('width', '120px')
          await expect(thumbnail).toHaveCSS('height', '90px')
          await expect(reader.getByText(caption, { exact: true })).toBeVisible()
          await reader.screenshot({ path: test.info().outputPath('reader.png') })
          return created
        })

        await test.step('ボタン、キーボード、マウスで画像ビューワを操作する', () => exerciseViewer(page, thumbnail))

        await test.step('原本とメタデータが本人のセッションに限定される', async () => {
          const original = await get(page, path)
          expect(original.status()).toBe(200)
          expect(original.headers()['content-type']).toBe('image/png')
          expect(await original.body()).toEqual(png)
          const metadata = await get(page, path + '/metadata')
          expect(metadata.status()).toBe(200)
          expect(await metadata.json()).toEqual(image)

          const other = await browser.newContext({ ignoreHTTPSErrors: true })
          try {
            const visitor = await other.newPage()
            await register(visitor, harness.url, 'image-visitor')
            const list = await get(visitor, imagesPath)
            expect(list.status()).toBe(200)
            const visible: ImageList = await list.json()
            expect(visible.images).toEqual([])
            for (const target of [path, path + '/metadata']) {
              const denied = await get(visitor, target)
              expect(denied.status(), target).toBe(404)
              expect(await denied.json()).toMatchObject({ error: 'not_found' })
            }
          } finally {
            await other.close()
          }
        })

        await test.step('画像の削除を確認し、開いている文書と再読み込み後の Alt を確認する', async () => {
          const manager = await openManager(page)
          const details = manager.getByRole('region', { name: '画像情報', exact: true })
          const warning = details.getByText(`「${displayName}」を削除しますか？`, { exact: false })
          await expect(details.getByRole('heading', { name: displayName, exact: true })).toBeVisible()
          await button(manager, '削除').click()
          await expect(warning).toBeVisible()
          await button(details, 'キャンセル').click()
          expect((await get(page, path)).status()).toBe(200)

          await button(manager, '削除').click()
          await expect(warning).toBeVisible()
          expect((await postFrom(button(details, '削除する'), path + '/delete')).status()).toBe(204)
          await expect(manager.getByText('画像を削除しました。', { exact: true })).toBeVisible()
          await expect(details).toBeHidden()
          await button(manager, '閉じる').click()

          const assertFallback = async () => {
            await expect(reader.getByText(alt, { exact: true })).toBeVisible()
            await expect(reader.getByText(caption, { exact: true })).toBeVisible()
            await expect(thumbnail).toHaveCount(0)
          }
          await assertFallback()
          expect((await get(page, path)).status()).toBe(404)
          await page.reload()
          await expect(reader).toHaveAttribute('aria-busy', 'false')
          await assertFallback()
          const stored = await snapshot(page, entry.key)
          expect(stored.body?.['doc-root'].children).toContainEqual(
            expect.objectContaining({ type: 'image', image_key: image.key, alt, element_description: caption }),
          )
        })
      } finally {
        await harness.close()
      }
    })
  })
}

test('挿入画面で登録結果を受け取る前に中止し、再試行しても容量を二重に計上しない', async ({ page, library }) => {
  const create = await openChildPageDialog(page)
  await pageTitle(create).fill(title)
  const { entry } = await confirmPage(page, title)
  const picker = await openPicker(page)
  await button(picker, '画像をアップロード').click()
  const png = await moonSample(page)
  await picker.getByLabel('画像ファイルを選択', { exact: true }).setInputFiles({
    name: filename, mimeType: 'application/octet-stream', buffer: png,
  })

  // Deliver the request to the real server but hold the first response until
  // the user has stopped the transfer. Retrying must find the same upload.
  let registered!: (image: AccountImage) => void
  let rejectUpload!: (error: unknown) => void
  const firstResponse = new Promise<AccountImage>((resolve, reject) => {
    registered = resolve
    rejectUpload = reject
  })
  let release!: () => void
  const cancelled = new Promise<void>(resolve => { release = resolve })
  await page.route(library.url + imagesPath, async route => {
    if (route.request().method() !== 'POST') return route.continue()
    try {
      const saved = await route.fetch()
      if (saved.status() !== 201) throw new Error('画像登録 HTTP ' + saved.status())
      registered(await saved.json())
      await cancelled
      await route.abort()
    } catch (error) {
      rejectUpload(error)
    }
  }, { times: 1 })
  let image: AccountImage
  try {
    await button(picker, 'アップロード').click()
    image = await firstResponse
    await button(picker, 'アップロードを中止').click()
    await expect(picker.getByRole('alert')).toContainText('送信を中止しました')
  } finally {
    release()
  }
  const retry = await postFrom(button(picker, '再試行'), imagesPath)
  expect(await retry.json()).toEqual(image)
  expect(await (await get(page, imagesPath)).json()).toMatchObject({
    images: [image], used_bytes: png.byteLength, reserved_bytes: 0,
  })
  await button(picker, '選択').click()
  const settings = dialog(page, '画像の設定')
  await expect(settings.getByRole('radio', { name: 'インライン画像', exact: true })).toBeChecked()
  await settings.getByRole('radio', { name: 'ブロック画像', exact: true }).check()
  await settings.getByRole('checkbox', { name: 'ビューワを利用' }).uncheck()
  await settings.getByRole('checkbox', { name: 'サムネイルを利用' }).check()
  await settings.getByLabel('高さ', { exact: true }).fill('5em')
  await button(settings, '挿入').click()
  const save = button(form(page), '保存')
  expect((await postFrom(save, editPath(entry.key))).status()).toBe(200)
  await expect(save).toBeDisabled()
  await button(form(page), '閲覧に戻る').click()
  const thumbnail = article(page, title).getByRole('img', { name: image.display_name, exact: true })
  await expect(thumbnail).toHaveJSProperty('naturalWidth', dimensions.width)
  expect(await thumbnail.evaluate(el => {
    const { width, height } = el.getBoundingClientRect()
    const em = Number.parseFloat(getComputedStyle(el).fontSize)
    return height === 5 * em && Math.abs(width / height - 4 / 3) < 0.001
  })).toBe(true)
  await thumbnail.click()
  await expect(dialog(page, '画像ビューワ')).toHaveCount(0)
})
