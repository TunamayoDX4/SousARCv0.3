import { test as base, expect, type Locator, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import type { EditableBody } from '../../src/reader/types'

export const test = base.extend<{}, { editorOrigin: string }>({
  editorOrigin: [async ({}, use) => {
    const server = await createServer({
      root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false,
      server: { host: '127.0.0.1', port: 0 }, appType: 'custom', logLevel: 'error',
    })
    try {
      await server.listen()
      await use(server.resolvedUrls!.local[0])
    } finally { await server.close() }
  }, { scope: 'worker' }],
  page: async ({ page, editorOrigin }, use) => {
    await page.route('**/src/App.tsx*', route => route.fulfill({ contentType: 'text/javascript',
      body: "export { default } from '/tests/e2e/fixtures/editor-context-coordinates.tsx'" }))
    await page.route('**/editor-context-coordinates.html', route => route.fulfill({ contentType: 'text/html',
      body: '<!doctype html><meta charset="utf-8"><div id="root"></div><script type="module" src="/src/main.tsx"></script>' }))
    await page.goto(`${editorOrigin}editor-context-coordinates.html`)
    await expect(page.locator('.richtext-body h1')).toHaveText('Context menu fixture')
    await use(page)
  },
})

export const table = (page: Page, anchor = 'filled-table') => page.locator(`.richtext-body .reader-table[data-anchor="${anchor}"]`)
export const cell = (page: Page, name: string) => table(page).locator('th, td').filter({ hasText: name })
export const readBody = async (page: Page): Promise<EditableBody> => JSON.parse((await page.getByTestId('body').textContent())!)
export type Point = { x: number; y: number }

export async function center(target: Locator): Promise<Point> {
  await target.scrollIntoViewIfNeeded()
  const { x, y, width, height } = (await target.boundingBox())!
  return { x: Math.floor(x + width / 2), y: Math.floor(y + height / 2) }
}

export async function selectCells(page: Page, from: string, to: string) {
  await cell(page, from).click()
  await cell(page, to).click({ modifiers: ['Shift'] })
  await expect(cell(page, to)).toHaveClass(/table-cell-selected/)
}
