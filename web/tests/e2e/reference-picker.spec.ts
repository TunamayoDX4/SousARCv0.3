import { expect, test, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'
import { createServer, type ViteDevServer } from 'vite'
import type { EditableBody, TableNode } from '../../src/reader/types.ts'
import type { RangeTarget } from '../../src/references/types.ts'
import { nodeKey } from './reference-library.ts'

const rootKey = '01900123-4567-7000-8000-000000000011'
const sourceKey = '01900123-4567-7000-8000-000000000012'
const exportOne = '01900123-4567-7000-8000-000000000013'
const exportTwo = '01900123-4567-7000-8000-000000000014'
const sourceParent = nodeKey(), sourceLeaf = nodeKey()
const range: RangeTarget = { kind: 'range', parent: sourceParent, start: { key: sourceLeaf, offset: 0 }, end: { key: sourceLeaf, offset: 2 } }
const sourceText = '新しい本文'
const firstRow = nodeKey(), secondRow = nodeKey(), owner = nodeKey(), tableKey = nodeKey()
const plain = (text: string) => ({ type: 'table_cell' as const, key: nodeKey(),
  children: [{ type: 'text' as const, key: nodeKey(), text }] })
const table: TableNode<true> = {
  type: 'table', header: { metadata: { key: tableKey, display_name: '隊員一覧' }, settings: {} },
  body: { rows: [
    { type: 'table_row', key: firstRow, cols: [{ ...plain('結合した隊員'), key: owner, rowspan: 2 }, plain('甲')] },
    { type: 'table_row', key: secondRow, cols: [{ type: 'dummy', count: 1 }, plain('乙')] },
  ] },
}
const source: EditableBody = {
  schema_version: 13,
  'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '保存済みの設定' }, children: [
    { type: 'paragraph', key: sourceParent, children: [{ type: 'text', key: sourceLeaf, text: sourceText }] },
    table,
  ] },
  metadata: { exports: [
    { id: exportOne, name: '種類が変わった輸出', target: { kind: 'table', key: tableKey } },
    { id: exportTwo, name: '実セルの輸出', target: { kind: 'cell', table: tableKey, key: owner } },
  ] },
}

const paragraphKey = nodeKey(), paragraphLeaf = nodeKey(), referenceKey = nodeKey()
const local: EditableBody = {
  schema_version: 13,
  'doc-root': { type: 'section', anchor: nodeKey(), heading: { level: 1, title: '原稿' }, children: [
    { type: 'paragraph', key: paragraphKey, children: [{ type: 'text', key: paragraphLeaf, text: '一行目\n二行目' }] },
  ] },
}
let server: ViteDevServer

test.use({ browserName: 'chromium', viewport: { width: 600, height: 800 } })
test.beforeAll(async () => {
  server = await createServer({
    root: fileURLToPath(new URL('../../', import.meta.url)), configFile: false, appType: 'custom', logLevel: 'silent',
    cacheDir: 'node_modules/.vite-reference-picker',
    server: { host: '127.0.0.1', port: 0, ws: false },
    plugins: [{
      name: 'reference-picker-fixture',
      resolveId(id) { return id === 'reference-picker-fixture' ? '\0' + id : undefined },
      load(id) {
        if (id !== '\0reference-picker-fixture') return
        return `
          import '/src/theme.css'
          import { createElement as h } from 'react'
          import { createRoot } from 'react-dom/client'
          import { NodeSelection, TextSelection } from 'prosemirror-state'
          import { ReferenceDialog } from '/src/editor/ReferenceDialog.tsx'
          import { createEditorState } from '/src/editor/state.ts'
          import { docToBody } from '/src/editor/adapter.ts'
          const body = ${JSON.stringify(local)}
          const mode = new URLSearchParams(location.search).get('mode')
          const referenceKey = '${referenceKey}'
          const paragraph = body['doc-root'].children[0]
          if (mode === 'range') paragraph.children.push({ type: 'inline_reference', key: referenceKey,
            ref: { kind: 'retrieve', document: '${sourceKey}', target: ${JSON.stringify(range)}, basis: 'a'.repeat(64) } })
          if (mode === 'import') paragraph.children.push({ type: 'inline_reference', key: referenceKey,
            ref: { kind: 'import', document: '${sourceKey}', export_id: '${exportOne}' } })
          if (mode === 'snippet') body['doc-root'].children.push({ type: 'block_reference', key: referenceKey,
            ref: { kind: 'snippet', document: '${sourceKey}', mode: 'full' } })
          let state = createEditorState(body)
          let position = 0
          state.doc.descendants((node, at) => {
            if (node.attrs.key === (mode === 'export' ? '${paragraphKey}' : referenceKey)) position = at
          })
          state = state.apply(state.tr.setSelection(mode === 'export' ?
            TextSelection.create(state.doc, position + 5, position + 8) : NodeSelection.create(state.doc, position)))
          const root = createRoot(document.querySelector('main'))
          root.render(h(ReferenceDialog, {
            request: { action: mode === 'export' ? 'export' : 'edit', state }, body: docToBody(state.doc),
            documentKey: '${rootKey}', close: () => root.unmount(),
            apply: tr => {
              document.body.dataset.saved = JSON.stringify(docToBody(state.apply(tr).doc))
              root.unmount()
            },
          }))
        `
      },
    }],
  })
  await server.listen()
})
test.afterAll(async () => { await server?.close() })

async function mount(page: Page, mode: string) {
  const access = { denied: false }
  await page.route('**/api/v1/reference-sources', route => {
    const query = route.request().postDataJSON()
    if (query.check) return route.fulfill(access.denied ? { status: 409 } : { json: { sources: [] } })
    return route.fulfill({ json: { sources: [access.denied ? { key: sourceKey } :
      { key: sourceKey, title: '保存済みの設定', version: 'v1', body: source }] } })
  })
  await page.route('**/picker.html?*', route => route.fulfill({
    contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><main></main><script type="module" src="/@id/reference-picker-fixture"></script>',
  }))
  await page.goto(server.resolvedUrls!.local[0] + 'picker.html?mode=' + mode)
  const dialog = page.locator('dialog.reference-dialog')
  await expect(dialog).toBeVisible()
  return { dialog, access }
}

async function saved(page: Page): Promise<EditableBody> {
  await expect(page.locator('body')).toHaveAttribute('data-saved', /.+/)
  return JSON.parse((await page.locator('body').getAttribute('data-saved'))!)
}

test('輸出は編集中の行をそのまま使え、書記素の端点だけを保存する', async ({ page }) => {
  const { dialog } = await mount(page, 'export')
  await dialog.getByLabel('表示名').fill('二行目')
  await dialog.getByRole('button', { name: 'この行', exact: true }).click()
  await expect(dialog.locator('.reference-preview')).toContainText('二行目')
  await expect(dialog.locator('.reference-preview')).not.toContainText('一行目')
  await dialog.getByRole('button', { name: '輸出を保存' }).click()
  expect((await saved(page)).metadata?.exports?.[0].target).toEqual({
    kind: 'range', parent: paragraphKey, start: { key: paragraphLeaf, offset: 4 }, end: { key: paragraphLeaf, offset: 7 },
  })
})

test('範囲取寄は旧 basis の不一致から自動更新せず、明示的に原文を選んで修復する', async ({ page }) => {
  const { dialog } = await mount(page, 'range')
  const confirm = dialog.getByRole('button', { name: '変更を確定' })
  await expect(dialog).toContainText('原文を読んで範囲を選び直してください')
  await expect(confirm).toBeDisabled()
  const field = dialog.getByRole('textbox', { name: '原文（文字を選択）' })
  await field.focus()
  await field.press('Control+Home')
  await field.press('Control+a')
  await dialog.getByRole('button', { name: '選択した文字範囲を採用' }).click()
  await expect(dialog.locator('.reference-preview').last()).toContainText(sourceText)
  await confirm.click()
  const paragraph = (await saved(page))['doc-root'].children[0]
  if (paragraph.type !== 'paragraph' || paragraph.children.at(-1)?.type !== 'inline_reference') throw new Error('inline reference expected')
  const ref = paragraph.children.at(-1)!
  expect(ref).toMatchObject({ key: referenceKey, type: 'inline_reference', ref: {
    kind: 'retrieve', document: sourceKey, target: { ...range, end: { key: sourceLeaf, offset: 5 } }, basis: expect.stringMatching(/^[0-9a-f]{64}$/),
  } })
  expect(JSON.stringify(ref)).not.toContain('a'.repeat(64))
  expect(JSON.stringify(ref)).not.toContain(sourceText)
})

test('種別が変わった輸出の修復と確定時の閲覧拒否を扱う', async ({ page }) => {
  const { dialog, access } = await mount(page, 'import')
  const confirm = dialog.getByRole('button', { name: '変更を確定' })
  await expect(dialog).toContainText('現在の参照と同じ挿入形式の対象を選んでください')
  await expect(confirm).toBeDisabled()
  await dialog.getByLabel('輸出定義').selectOption(exportTwo)
  await expect(dialog.locator('.reference-preview').last()).toContainText('結合した隊員')
  await expect(confirm).toBeEnabled()
  access.denied = true
  await confirm.click()
  await expect(dialog).toContainText('参照先を利用できません')
  await expect(dialog).not.toContainText('結合した隊員')
  await expect(confirm).toBeDisabled()
  await expect(page.locator('body')).not.toHaveAttribute('data-saved')
})

test('個別行スニペットは結合セルの拡大を確認してから行キーを保存する', async ({ page }) => {
  const { dialog } = await mount(page, 'snippet')
  await dialog.getByLabel('抜粋元').selectOption('rows')
  await dialog.getByRole('combobox', { name: '表', exact: true }).selectOption(tableKey)
  await dialog.getByLabel('開始行').fill('2')
  await dialog.getByLabel('終了行').fill('2')
  await expect(dialog).toContainText('範囲を 1〜2行、1〜2列 に拡大')
  const confirm = dialog.getByRole('button', { name: '変更を確定' })
  await expect(confirm).toBeDisabled()
  await dialog.getByRole('button', { name: '拡大した範囲を採用' }).click()
  await expect(dialog.locator('.reference-preview').last()).toContainText('結合した隊員')
  await confirm.click()
  expect((await saved(page))['doc-root'].children.at(-1)).toMatchObject({
    type: 'block_reference', key: referenceKey, ref: { kind: 'snippet', mode: 'full', document: sourceKey,
      target: { kind: 'row', table: tableKey, keys: [firstRow, secondRow] } },
  })
})
