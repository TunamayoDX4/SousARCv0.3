import { expect, type Locator, type Page } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { editPath, form, money } from './editor-library.ts'

export const tableTab = (page: Page, name: string) => form(page).getByRole('tab', { name, exact: true })
export const body = (page: Page) => form(page).getByRole('textbox', { name: '本文', exact: true })
export const dialog = (page: Page) => page.locator('dialog.formula-window')
export const expression = (page: Page) => dialog(page).getByRole('textbox', { name: '式', exact: true })

export async function save(page: Page, key = money.key) {
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === editPath(key) && r.request().method() === 'POST'),
    button(form(page), '保存').click(),
  ])
  expect(response.status()).toBe(200)
  await expect(button(form(page), '保存')).toBeDisabled()
}

export async function start(page: Page, cell: Locator) {
  await cell.click()
  await tableTab(page, '関数').click()
  await button(form(page), '関数セルに切り替え').click()
  await expect(expression(page)).toBeFocused()
}

export async function replace(cell: Locator, text: string) {
  await cell.click()
  await cell.evaluate(element => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const selection = getSelection()!
    selection.removeAllRanges()
    selection.addRange(range)
  })
  await cell.page().keyboard.insertText(text)
  await expect(cell).toHaveText(text)
}
