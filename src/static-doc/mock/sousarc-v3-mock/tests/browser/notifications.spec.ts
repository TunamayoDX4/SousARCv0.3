import { expect, test } from '@playwright/test'
import type { Locator, Page } from '@playwright/test'
import { ready } from './helpers.ts'

function trigger(page: Page) {
  return page.getByRole('button', { name: /^通知、未読\d+件$/ })
}

function panel(page: Page) {
  return page.getByRole('region', { name: '通知一覧', exact: true })
}

async function openNotification(page: Page, link: Locator) {
  const popupPromise = page.waitForEvent('popup')
  await link.click()
  const popup = await popupPromise
  await popup.close()
}

async function heights(page: Page) {
  return panel(page).evaluate((element) => {
    const style = getComputedStyle(element)
    return {
      actual: element.getBoundingClientRect().height,
      sixRows: [...element.querySelectorAll('li')].slice(0, 6)
        .reduce((height, row) => height + row.getBoundingClientRect().height, 0)
        + parseFloat(style.borderTopWidth) + parseFloat(style.borderBottomWidth),
      viewportLimit: (innerHeight - document.querySelector('#root > header')!.getBoundingClientRect().height) * 0.8,
      scrollHeight: element.scrollHeight,
      clientHeight: element.clientHeight,
    }
  })
}

test('hover crosses the balloon bridge and list without changing the layout or unread count', async ({ page }, testInfo) => {
  await ready(page)
  const headerBefore = await page.locator('#root > header').boundingBox()
  const workspaceBefore = await page.locator('.app-workspace').boundingBox()
  await expect(trigger(page)).toHaveAttribute('aria-expanded', 'false')
  await trigger(page).hover()
  await expect(panel(page)).toBeVisible()
  await expect(page.locator('.notification-popover')).toHaveAttribute('data-mode', 'hover')
  await expect(panel(page).getByRole('link')).toHaveCount(8)
  const bounds = (await page.locator('#notify-balloon').boundingBox())!
  await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + bounds.height + 4)
  await expect(panel(page)).toBeVisible()
  await panel(page).getByRole('link').first().hover()
  await expect(panel(page)).toBeVisible()
  await trigger(page).hover()
  await expect(trigger(page)).toHaveAccessibleName('通知、未読8件')
  expect(await page.locator('#root > header').boundingBox()).toEqual(headerBefore)
  expect(await page.locator('.app-workspace').boundingBox()).toEqual(workspaceBefore)
  await page.screenshot({ path: testInfo.outputPath('notifications-desktop.png') })
  await page.getByRole('textbox', { name: '検索語', exact: true }).hover()
  await expect(panel(page)).toBeHidden()
  await expect(trigger(page)).toHaveAttribute('aria-expanded', 'false')
})

test('click pins a hovered list until an outside click, including repeated trigger and internal clicks', async ({ page }) => {
  await ready(page)
  await trigger(page).hover()
  await trigger(page).click()
  await expect(page.locator('.notification-popover')).toHaveAttribute('data-mode', 'pinned')
  const search = page.getByRole('textbox', { name: '検索語', exact: true })
  await search.hover()
  await expect(panel(page)).toBeVisible()
  await trigger(page).click()
  await panel(page).click({ position: { x: 1, y: 1 } })
  await page.keyboard.press('Escape')
  await search.focus()
  await expect(panel(page)).toBeVisible()
  await expect(trigger(page)).toHaveAccessibleName('通知、未読8件')
  await search.click()
  await expect(panel(page)).toBeHidden()
  await expect(search).toBeFocused()
  // Reopening starts a transient hover again, rather than preserving the previous pin.
  await trigger(page).hover()
  await expect(page.locator('.notification-popover')).toHaveAttribute('data-mode', 'hover')
  await search.hover()
  await expect(panel(page)).toBeHidden()
})

test('only opening an individual notification marks it read, once, until a page reload', async ({ page }) => {
  await ready(page)
  await trigger(page).click()
  const link = panel(page).getByRole('link', { name: /v3実装資料/ })
  await expect(link).toContainText('未読')
  await openNotification(page, link)
  await expect(trigger(page)).toHaveAccessibleName('通知、未読7件')
  await expect(link).toContainText('既読')
  await expect(panel(page).locator('a[data-opened="false"]')).toHaveCount(7)
  await expect(panel(page)).toBeVisible()
  await openNotification(page, link)
  await expect(trigger(page)).toHaveAccessibleName('通知、未読7件')
  await page.getByRole('textbox', { name: '検索語', exact: true }).click()
  await trigger(page).click()
  await expect(link).toContainText('既読')
  await page.getByRole('textbox', { name: '検索語', exact: true }).click()
  await page.reload()
  await expect(trigger(page)).toHaveAccessibleName('通知、未読8件')
  await trigger(page).click()
  await expect(panel(page).locator('a[data-opened="false"]')).toHaveCount(8)
})

test('opening all notifications hides the badge and keeps the read notifications in the list', async ({ page }) => {
  await ready(page)
  await trigger(page).click()
  const links = panel(page).getByRole('link')
  for (let index = 0; index < 8; index++) await openNotification(page, links.nth(index))
  await expect(trigger(page)).toHaveAccessibleName('通知、未読0件')
  await expect(page.locator('#notify-balloon .notify-count')).toHaveCount(0)
  await expect(panel(page).locator('a[data-opened="true"]')).toHaveCount(8)
  await expect(panel(page)).toBeVisible()
})

test('the list caps at six rows or 80 percent below the header, resizes and scrolls inside the viewport', async ({ page }, testInfo) => {
  await ready(page)
  await trigger(page).click()
  await expect.poll(async () => {
    const size = await heights(page)
    return Math.abs(size.actual - Math.min(size.sixRows, size.viewportLimit))
  }).toBeLessThan(1)
  const desktop = await heights(page)
  expect(desktop.sixRows).toBeLessThan(desktop.viewportLimit)
  expect(desktop.scrollHeight).toBeGreaterThan(desktop.clientHeight)

  await page.setViewportSize({ width: 1440, height: 420 })
  await expect.poll(async () => {
    const size = await heights(page)
    return Math.abs(size.actual - size.viewportLimit)
  }).toBeLessThan(1)

  await page.setViewportSize({ width: 390, height: 844 })
  await expect.poll(async () => {
    const bounds = (await panel(page).boundingBox())!
    return bounds.x >= 7.5 && bounds.x + bounds.width <= 382.5
  }).toBe(true)
  await expect.poll(async () => {
    const size = await heights(page)
    return Math.abs(size.actual - Math.min(size.sixRows, size.viewportLimit))
  }).toBeLessThan(1)
  await panel(page).hover()
  await page.mouse.wheel(0, 2000)
  await expect(panel(page).getByRole('link').last()).toBeInViewport({ ratio: 1 })
  expect(await panel(page).evaluate((element) => element.scrollTop)).toBeGreaterThan(0)
  await page.screenshot({ path: testInfo.outputPath('notifications-narrow.png') })

  // Recalculate against the real header height, rather than a hard-coded header constant.
  await page.locator('#root > header').evaluate((element) => { (element as HTMLElement).style.minHeight = '110px' })
  await page.setViewportSize({ width: 390, height: 420 })
  await expect.poll(async () => {
    const size = await heights(page)
    return Math.abs(size.actual - size.viewportLimit)
  }).toBeLessThan(1)
})

test('Enter and Space pin the list and keyboard link activation marks only that notification read', async ({ page }) => {
  await ready(page)
  await trigger(page).focus()
  await trigger(page).press('Enter')
  await expect(page.locator('.notification-popover')).toHaveAttribute('data-mode', 'pinned')
  await page.keyboard.press('Tab')
  const link = panel(page).getByRole('link').first()
  await expect(link).toBeFocused()
  const popupPromise = page.waitForEvent('popup')
  await link.press('Enter')
  await (await popupPromise).close()
  await expect(trigger(page)).toHaveAccessibleName('通知、未読7件')
  await page.getByRole('textbox', { name: '検索語', exact: true }).click()
  await trigger(page).focus()
  await trigger(page).press('Space')
  await expect(page.locator('.notification-popover')).toHaveAttribute('data-mode', 'pinned')
})

test('a hundred unread notifications show 99+ while retaining the exact accessible count', async ({ page }) => {
  await page.route('**/src/app/notifications/mockNotifications.ts', (route) => route.fulfill({
    contentType: 'application/javascript',
    body: `export const mockNotifications = Array.from({ length: 100 }, (_, index) => ({
      id: String(index), title: '通知 ' + index, description: 'テスト用の通知', href: '/implementation-review/'
    }));`,
  }))
  await ready(page)
  await expect(trigger(page)).toHaveAccessibleName('通知、未読100件')
  await expect(page.locator('#notify-balloon .notify-count')).toHaveText('99+')
  await trigger(page).click()
  await openNotification(page, panel(page).getByRole('link').first())
  await expect(trigger(page)).toHaveAccessibleName('通知、未読99件')
  await expect(page.locator('#notify-balloon .notify-count')).toHaveText('99')
})

test.describe('touch notifications', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } })

  test('tapping the balloon pins the list until tapping outside', async ({ page }) => {
    await ready(page)
    await trigger(page).tap()
    await expect(page.locator('.notification-popover')).toHaveAttribute('data-mode', 'pinned')
    await trigger(page).tap()
    await expect(panel(page)).toBeVisible()
    await page.getByRole('textbox', { name: '検索語', exact: true }).tap()
    await expect(panel(page)).toBeHidden()
  })
})
