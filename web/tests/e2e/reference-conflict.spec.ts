import { expect, type Page } from '@playwright/test'
import type { EditableBody } from '../../src/reader/types.ts'
import type { DocumentExport } from '../../src/references/types.ts'
import { button } from './auth-helpers.ts'
import { edit, editPath, entry, form, life, snapshot, test, tree } from './editor-library.ts'
import { exportId, nodeKey, replaceBody } from './reference-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1230, height: 880 } })

const apply = (page: Page) => button(form(page), '自分の変更を最新版に適用')
const secondId = '01900123-4567-7000-8000-000000000012'

async function exportsDialog(page: Page) {
  await form(page).getByRole('tab', { name: '参照', exact: true }).click()
  await button(form(page).getByRole('toolbar', { name: '本文の書式' }), '輸出一覧').click()
  return page.locator('dialog.reference-dialog')
}

async function start(page: Page, includeSecond = false) {
  const anchor = nodeKey()
  const first: DocumentExport = { id: exportId, name: '原稿', target: { kind: 'section', key: anchor } }
  const second: DocumentExport = { id: secondId, name: '資料', target: { kind: 'heading', key: anchor } }
  const original: EditableBody = {
    schema_version: 11, metadata: { exports: includeSecond ? [first, second] : [first] },
    'doc-root': { type: 'section', anchor, heading: { level: 1, title: '人物設定' }, children: [] },
  }
  await replaceBody(page, life.key, original)
  await entry(tree(page), life.title).dblclick()
  await edit(page, '基本')
  const modal = await exportsDialog(page)
  await modal.getByLabel('表示名').fill('手元で改名')
  await button(modal, '変更を確定').click()
  return { original, first, second, renamed: { ...first, name: '手元で改名' } }
}

async function save(page: Page, status: number) {
  const response = page.waitForResponse(r => r.request().method() === 'POST' && new URL(r.url()).pathname === editPath(life.key))
  await button(form(page), '保存').click()
  expect((await response).status()).toBe(status)
  if (status === 409) await expect(apply(page)).toBeVisible()
  else await expect(form(page).locator('.editor-save-status')).toContainText('作業版')
}

async function verifyReload(page: Page, expected: DocumentExport[]) {
  await save(page, 200)
  await page.reload()
  const modal = await exportsDialog(page)
  const select = modal.getByLabel('輸出定義')
  await expect(select.getByRole('option')).toHaveCount(expected.length)
  for (const item of expected) {
    await select.selectOption(item.id)
    await expect(modal.getByLabel('表示名')).toHaveValue(item.name)
  }
  const saved = (await snapshot(page, life.key)).body!
  expect(saved.schema_version).toBe(11)
  expect(saved.metadata?.exports).toEqual(expected)
}

test('最新版で追加された輸出と下書きの改名を一緒に保存し、再読込しても両方を保つ', async ({ page, library: _ }) => {
  const { original, first, second, renamed } = await start(page)
  await replaceBody(page, life.key, { ...original, metadata: { exports: [first, second] } })
  await save(page, 409)
  await button(form(page), '最新版を確認').click()
  const latest = form(page).getByRole('region', { name: 'サーバーの最新版' })
  await expect(latest).toContainText('輸出一覧')
  await expect(latest).toContainText('原稿')
  await expect(latest).toContainText('資料')
  await expect(latest).toContainText(secondId)
  await expect(form(page).getByRole('radio')).toHaveCount(0)
  await apply(page).click()
  await verifyReload(page, [renamed, second])
})

test('改名と解除が競合した各 ID で下書きか最新版を選んでから適用する', async ({ page, library: _ }) => {
  const { original, renamed, second } = await start(page, true)
  const modal = await exportsDialog(page)
  await modal.getByLabel('輸出定義').selectOption(secondId)
  await button(modal, '輸出を解除').click()
  await button(modal, '解除する').click()
  const remote = { ...second, name: '別の編集で改名' }
  await replaceBody(page, life.key, { ...original, metadata: { exports: [remote] } })
  await save(page, 409)
  const firstGroup = form(page).getByRole('group', { name: '輸出 ID ' + exportId })
  const secondGroup = form(page).getByRole('group', { name: '輸出 ID ' + secondId })
  await expect(firstGroup.getByRole('radio', { name: /最新版.*解除/ })).not.toBeChecked()
  await expect(secondGroup.getByRole('radio', { name: /下書き.*解除/ })).not.toBeChecked()
  await expect(apply(page)).toBeDisabled()
  await firstGroup.getByRole('radio', { name: /下書き.*手元で改名.*節全体/ }).check()
  await expect(apply(page)).toBeDisabled()
  await secondGroup.getByRole('radio', { name: /最新版.*別の編集で改名.*見出しのみ/ }).check()
  await apply(page).click()
  await verifyReload(page, [remote, renamed])
})
