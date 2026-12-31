import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type { EditableBody } from '../../src/reader/types.ts'
import { exportId, nodeKey, sourceText } from './reference-library.ts'

const documentKey = '01900123-4567-7000-8000-000000000001'
const key = '01900123-4567-7000-8000-000000000002'
const anchor = nodeKey()
const source: EditableBody = {
  schema_version: 11,
  'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '人物設定' }, children: [
    { type: 'section', anchor, heading: { level: 2, title: '北の港' }, children: [
      { type: 'paragraph', key: nodeKey(), children: [{ type: 'text', key: nodeKey(), text: sourceText }] },
    ] },
  ] },
  metadata: { exports: [{ id: exportId, name: '隊員の資料', target: { kind: 'section', key: anchor } }] },
}
const body: EditableBody = {
  schema_version: 11,
  'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '第一章' }, children: [
    { type: 'block_reference', key: nodeKey(), ref: { kind: 'index' } },
    { type: 'block_reference', key: nodeKey(), ref: { kind: 'import', document: key, export_id: exportId } },
    { type: 'block_reference', key: nodeKey(), ref: { kind: 'snippet', document: key, mode: 'sections' } },
  ] },
}

let server: ViteDevServer

test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false, appType: 'custom', logLevel: 'silent',
    server: { host: '127.0.0.1', port: 0, ws: false },
    plugins: [{
      name: 'reference-lifecycle',
      resolveId(id) { return id === 'reference-lifecycle' ? '\0' + id : undefined },
      load(id) {
        if (id !== '\0reference-lifecycle') return
        return `
          import { createElement } from 'react'
          import { createRoot } from 'react-dom/client'
          import { RichTextEditor } from '/src/editor/RichTextEditor.tsx'
          createRoot(document.querySelector('main')).render(createElement(RichTextEditor, {
            sessionId: 'fixture', title: '第一章', documentKey: '${documentKey}', initialBody: ${JSON.stringify(body)},
            onChange() {}, onDocumentLink() {}
          }))
        `
      },
    }],
  })
  await server.listen()
})
test.afterAll(async () => { await server?.close() })

async function mount(page: Page) {
  const requests = { reads: 0, checks: 0, deny: false, conflict: false, limited: false }
  await page.route('**/api/v1/reference-sources', async route => {
    const query = route.request().postDataJSON()
    if (query.check) {
      requests.checks++
      expect(query.check).toEqual({ [key]: 'v1' })
      return route.fulfill(requests.conflict ? { status: 409 } : { json: { sources: [] } })
    }
    requests.reads++
    expect(query.keys).toEqual([key])
    if (requests.limited) return route.fulfill({ json: { sources: [{ key, limited: true }] } })
    const record = requests.deny ? { key } : { key, version: 'v1', title: '原文の題名', body: source }
    await route.fulfill({ json: { sources: [record] } })
  })
  await page.route('**/editor.html', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><main></main><script type="module" src="/@id/reference-lifecycle"></script>' }))
  await page.goto(server.resolvedUrls!.local[0] + 'editor.html')
  const editor = page.locator('.richtext-body')
  const dialog = page.locator('dialog.reference-dialog')
  const imported = editor.locator('[data-reference="import"]')
  await expect(imported).toContainText(sourceText)
  await expect(editor.locator('[data-reference="snippet"]')).toContainText(sourceText)
  async function change(kind: string) {
    await editor.getByRole('button', { name: kind + 'を選択' }).click()
    await page.getByRole('tab', { name: '参照', exact: true }).click()
    await page.getByRole('button', { name: '変更', exact: true }).click()
    await expect(dialog).toBeVisible()
  }
  return { requests, editor, dialog, imported, change }
}

test('原文の容量超過を権限の失効と区別し、変更候補だけ再取得できる', async ({ page }) => {
  const { requests, dialog, imported, change } = await mount(page)
  requests.limited = true
  await change('輸入')
  await expect(dialog.getByRole('alert')).toContainText('参照の展開上限を超えました')
  await expect(dialog.getByRole('button', { name: '変更を確定' })).toBeDisabled()
  await expect(imported).toContainText(sourceText)
  requests.limited = false
  await dialog.getByRole('button', { name: '再試行' }).click()
  await expect(dialog.getByRole('button', { name: '変更を確定' })).toBeEnabled()
})

test('変更時の閲覧拒否で背後の本文と選択候補を破棄し、明示的な再取得で復帰する', async ({ page }) => {
  const { requests, editor, dialog, imported, change } = await mount(page)
  requests.deny = true
  await change('輸入')
  await expect(dialog.getByRole('alert')).toContainText('参照先を利用できません')
  await expect(imported).toContainText('参照先を利用できません')
  await expect(editor.locator('[data-reference="index"]')).toContainText('第一章')
  await expect(page.locator('body')).not.toContainText(/原文の題名|人物設定|隊員の資料|北窓隊の青葉/)
  await expect(dialog.getByRole('button', { name: '変更を確定' })).toBeDisabled()
  await dialog.getByRole('button', { name: 'キャンセル' }).click()
  requests.deny = false
  await imported.getByRole('button', { name: '再取得' }).click()
  await expect(imported).toContainText(sourceText)
})

test('スニペットの入力中は原文を再利用し、変換確定後と設定変更時に版を照合する', async ({ page }) => {
  const { requests, dialog, imported, change } = await mount(page)
  await change('スニペット')
  const preview = dialog.locator('.reference-preview').last()
  const confirm = dialog.getByRole('button', { name: '変更を確定' })
  const query = dialog.getByLabel('見出しの検索語')
  await expect(dialog.locator('.reference-preview').first()).toContainText(sourceText)
  await expect(preview).toContainText(sourceText)
  const reads = requests.reads
  for (const term of ['北', '北の', '北の港', '不一致', '港']) {
    const before = requests.checks
    await query.fill(term)
    await expect(preview).toContainText(term === '不一致' ? '条件に合う見出しがありません' : sourceText)
    expect(requests.checks).toBeGreaterThan(before)
    expect(requests.reads).toBe(reads)
  }
  const before = requests.checks
  await query.evaluate(input => input.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true })))
  await query.fill('みな')
  await expect(preview).not.toContainText(sourceText)
  await expect(confirm).toBeDisabled()
  await query.fill('港')
  await query.evaluate(input => input.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true })))
  await expect(preview).toContainText(sourceText)
  expect(requests.checks).toBe(before + 1)
  for (const lines of ['4', '5']) {
    const checks = requests.checks
    await dialog.getByLabel('行数').fill(lines)
    await expect(confirm).toBeEnabled()
    expect(requests.checks).toBeGreaterThan(checks)
    expect(requests.reads).toBe(reads)
  }
  requests.conflict = true
  await dialog.getByLabel('行数').fill('6')
  await expect(dialog.getByRole('alert')).toContainText('参照先を利用できません')
  await expect(dialog).not.toContainText(/人物設定|北の港|北窓隊の青葉/)
  await expect(imported).toContainText('参照先を利用できません')
  await expect(confirm).toBeDisabled()
  expect(requests.reads).toBe(reads)
  requests.conflict = false
  await dialog.getByRole('button', { name: '再試行' }).click()
  await expect(preview).toContainText(sourceText)
  await expect(confirm).toBeEnabled()
})
