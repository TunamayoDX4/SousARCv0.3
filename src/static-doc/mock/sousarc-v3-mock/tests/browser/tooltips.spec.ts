import { expect, test } from '@playwright/test'
import { ready } from './helpers.ts'

test('main tabs share the navigation height and show document names only in the common tooltip', async ({ page }, testInfo) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await ready(page)
  const nav = await page.locator('#doc-nav-tabs').boundingBox()
  const bar = await page.locator('.main-tab-bar').boundingBox()
  expect(Math.abs(nav!.height - bar!.height)).toBeLessThan(1)
  await expect(page.locator('.main-tab-bar')).not.toContainText('スプライト設定')
  const tab = page.getByRole('tab', { name: 'Tab0 ビューア', exact: true })
  await tab.hover()
  const tooltip = page.getByRole('tooltip')
  await expect(tooltip).toHaveText('スプライト設定')
  await expect(tab).toHaveAttribute('aria-describedby', await tooltip.getAttribute('id') ?? '')
  expect(await tooltip.evaluate((element) => element.parentElement === document.body)).toBe(true)
  await page.screenshot({ path: testInfo.outputPath('compact-tabs-tooltip.png') })
  await page.mouse.move(0, 0)
  await expect(tooltip).toBeHidden()
  await expect(tab).not.toHaveAttribute('aria-describedby')
  await page.getByRole('button', { name: 'スプライトの生態を開く', exact: true }).click()
  await tab.hover()
  await expect(tooltip).toHaveText('スプライトの生態')
  await expect(page.locator('[data-tooltip][title]')).toHaveCount(0)
  expect(errors).toEqual([])
})

test('keyboard focus, Escape and tab arrows work while preserving existing descriptions', async ({ page }) => {
  await ready(page)
  const tab = page.getByRole('tab', { name: 'Tab0 ビューア', exact: true })
  await tab.evaluate((element) => {
    const description = document.createElement('span')
    description.id = 'existing-tooltip-description'
    description.textContent = '既存の説明'
    description.hidden = true
    document.body.append(description)
    element.setAttribute('aria-describedby', description.id)
  })
  await tab.focus()
  const tooltip = page.getByRole('tooltip')
  await expect(tooltip).toHaveText('スプライト設定')
  expect((await tab.getAttribute('aria-describedby'))?.split(/\s+/)).toContain('existing-tooltip-description')
  await tab.press('Escape')
  await expect(tooltip).toBeHidden()
  await expect(tab).toBeFocused()
  await expect(tab).toHaveAttribute('aria-describedby', 'existing-tooltip-description')
  await page.locator('#search-input').focus()
  await tab.focus()
  await expect(tooltip).toBeVisible()
  await tab.press('End')
  const editor = page.getByRole('tab', { name: 'Tab1 編集', exact: true })
  await expect(editor).toBeFocused()
  await expect(editor).toHaveAttribute('aria-selected', 'true')
  await expect(tooltip).toHaveText('スプライト設定')
  await expect(editor).toHaveAttribute('aria-describedby', await tooltip.getAttribute('id') ?? '')
  await page.locator('#search-input').focus()
  await expect(tooltip).toBeHidden()
})

test('disabled add, formatting and save controls explain their state without gaining tab stops', async ({ page }) => {
  await ready(page)
  const add = page.getByRole('button', { name: '新しいタブ', exact: true })
  const wrapper = add.locator('..')
  await wrapper.hover()
  const tooltip = page.getByRole('tooltip')
  await expect(tooltip).toHaveText('このモックは2タブ固定です')
  await expect(add).toBeDisabled()
  expect(await wrapper.evaluate((element) => (element as HTMLElement).tabIndex)).toBe(-1)
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  const editor = page.getByRole('tabpanel', { name: 'Tab1 編集', exact: true })
  await expect(editor.getByRole('textbox', { name: '本文の仮編集' })).toBeVisible()
  const bold = editor.getByRole('button', { name: '太字', exact: true })
  await bold.locator('..').hover()
  await expect(tooltip).toHaveText('太字（デザイン表示）')
  await expect(bold).toBeDisabled()
  const save = editor.getByRole('button', { name: '保存', exact: true })
  await save.locator('..').hover()
  await expect(tooltip).toHaveText('このモックでは保存できません')
  await expect(tooltip).toHaveAttribute('data-side', 'top')
  await expect(save).toBeDisabled()
})

test('hovering the tooltip keeps it open and a canceled hover never opens later', async ({ page }) => {
  await ready(page)
  const trigger = page.getByRole('button', { name: '新しいタブ', exact: true }).locator('..')
  const tooltip = page.getByRole('tooltip')
  await trigger.hover()
  await expect(tooltip).toBeVisible()
  await tooltip.hover()
  await expect(tooltip).toBeVisible()
  await page.mouse.move(0, 0)
  await expect(tooltip).toBeHidden()
  await trigger.hover()
  await page.mouse.move(0, 0)
  // Cover the negative case beyond the 300ms opening delay.
  await page.waitForTimeout(450)
  await expect(tooltip).toBeHidden()
})

test('plain HTML triggers flip at viewport edges and remain bounded after resize', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  await ready(page)
  await page.evaluate(() => {
    const button = document.createElement('button')
    button.id = 'tooltip-edge-fixture'
    button.textContent = '位置確認'
    button.dataset.tooltip = '長い説明文です。'.repeat(300)
    button.style.cssText = 'position:fixed;left:2px;bottom:2px;padding:4px;z-index:50'
    document.body.append(button)
  })
  const trigger = page.locator('#tooltip-edge-fixture')
  const tooltip = page.getByRole('tooltip')
  await trigger.hover()
  await expect(tooltip).toBeVisible()
  await expect(tooltip).toHaveAttribute('data-side', 'top')
  let bounds = await tooltip.boundingBox()
  expect(bounds!.x).toBeGreaterThanOrEqual(8)
  expect(bounds!.y).toBeGreaterThanOrEqual(8)
  expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(1016.5)
  expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(632.5)
  await trigger.evaluate((element) => {
    element.style.cssText = 'position:fixed;right:2px;top:2px;padding:4px;z-index:50'
    element.dataset.tooltipSide = 'top'
  })
  await trigger.hover()
  await expect(tooltip).toHaveAttribute('data-side', 'bottom')
  // Keep a focus trigger while resizing moves the button away from the pointer.
  await trigger.focus()
  await page.setViewportSize({ width: 800, height: 500 })
  await expect.poll(async () => {
    bounds = await tooltip.boundingBox()
    return bounds !== null && bounds.x >= 8 && bounds.y >= 8
      && bounds.x + bounds.width <= 792.5 && bounds.y + bounds.height <= 492.5
  }).toBe(true)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  expect(await tooltip.evaluate((element) => getComputedStyle(element).transitionDuration)).toBe('0s')
})

test('tree controls use the common tooltip and update their description after activation', async ({ page }) => {
  await ready(page)
  const collapse = page.getByRole('button', { name: 'スプライトの文化を折りたたむ', exact: true })
  await collapse.hover()
  const tooltip = page.getByRole('tooltip')
  await expect(tooltip).toHaveText('子要素を折りたたむ')
  await expect(tooltip).toHaveAttribute('data-side', 'right')
  await collapse.click()
  await expect(tooltip).toBeHidden()
  const expand = page.getByRole('button', { name: 'スプライトの文化を展開する', exact: true })
  await page.mouse.move(0, 0)
  await expand.hover()
  await expect(tooltip).toHaveText('子要素を展開')
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).hover()
  await expect(tooltip).toHaveText('文書を再読み込み')
})

test('clipped or removed triggers close the tooltip and clean up the description', async ({ page }) => {
  await ready(page)
  await page.evaluate(() => {
    const container = document.createElement('div')
    container.id = 'tooltip-scroll-fixture'
    container.style.cssText = 'position:fixed;left:330px;top:150px;width:220px;height:80px;overflow:auto;z-index:50;background:white'
    const button = document.createElement('button')
    button.id = 'tooltip-scroll-button'
    button.textContent = 'スクロール確認'
    button.dataset.tooltip = 'スクロール領域の説明'
    const spacer = document.createElement('div')
    spacer.style.height = '400px'
    container.append(button, spacer)
    document.body.append(container)
  })
  const trigger = page.locator('#tooltip-scroll-button')
  const tooltip = page.getByRole('tooltip')
  await trigger.hover()
  await expect(tooltip).toHaveText('スクロール領域の説明')
  await page.locator('#tooltip-scroll-fixture').evaluate((element) => { element.scrollTop = element.scrollHeight })
  await expect(tooltip).toBeHidden()
  await expect(trigger).not.toHaveAttribute('aria-describedby')
  await page.locator('#tooltip-scroll-fixture').evaluate((element) => { element.scrollTop = 0 })
  await page.mouse.move(0, 0)
  await trigger.hover()
  await expect(tooltip).toBeVisible()
  await trigger.evaluate((element) => element.remove())
  await expect(tooltip).toBeHidden()
})
