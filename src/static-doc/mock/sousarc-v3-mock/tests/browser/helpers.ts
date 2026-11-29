import { readFile } from 'node:fs/promises'
import { expect } from '@playwright/test'
import type { Page } from '@playwright/test'
import type { BookDocument, WorkshopInfo } from '../../src/app/documents/types.ts'

const assets = new URL('../../src/assets/workshops/sousarc/', import.meta.url)
async function readAsset(path: string) {
  return JSON.parse(await readFile(new URL(path, assets), 'utf8'))
}

export const book: BookDocument = await readAsset('books/sprite-ideas.json')
export const workshop: WorkshopInfo = await readAsset('workshop-info.json')
export const settings = await readAsset('documents/sprite-settings.json')
export const life = await readAsset('documents/sprites-life.json')
export const culture = await readAsset('documents/sprites-culture.json')

// Vite also requests JSON URLs as modules; intercept only the source fetch.
export async function mockJson(page: Page, path: string, value: () => unknown) {
  await page.route(`**/${path}*`, (route) => {
    if (route.request().resourceType() !== 'fetch') return route.continue()
    return route.fulfill({ json: value() })
  })
}

export async function ready(page: Page) {
  await page.goto('/')
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
    .getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
}

export async function openEditor(page: Page) {
  await ready(page)
  await page.getByRole('tab', { name: 'Tab1 編集', exact: true }).click()
  const panel = page.getByRole('tabpanel', { name: 'Tab1 編集', exact: true })
  const body = panel.getByRole('textbox', { name: '本文の仮編集', exact: true })
  await expect(body).toBeVisible()
  return { panel, body }
}
