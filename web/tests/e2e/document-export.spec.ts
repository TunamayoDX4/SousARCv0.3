import { execFileSync } from 'node:child_process'
import { expect, type Locator, type Page } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { article, book, edit, entry, header, life, money, seedTags, test, titleField, tree } from './editor-library.ts'
import { bodyFunctionFixture, replaceBody, seedReferences } from './reference-library.ts'

const name = 'Markdown 一括出力'
const path = '/api/v1/document-exports'
const command = (page: Page) => page.getByRole('menuitem', { name, exact: true })
const dialog = (page: Page) => page.getByRole('dialog', { name, exact: true })
const submit = (page: Page) => button(dialog(page), 'ZIP をダウンロード')
const response = (page: Page) => page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === 'QUERY')

async function open(target: Locator) {
  const page = target.page()
  await target.click({ button: 'right' })
  await command(page).click()
  await expect(submit(page)).toBeVisible()
  return dialog(page)
}

type Row = { key: string; title: string; markdown: string; source?: string; revision: string;
  diagnostics: { issue: string; node_handle: string }[] }

async function download(page: Page, input: object, title: string) {
  const [file, reply] = await Promise.all([
    page.waitForEvent('download', { timeout: 70_000 }), response(page), submit(page).click(),
  ])
  expect(reply.status()).toBe(200)
  expect(reply.request().postDataJSON()).toEqual(input)
  expect(file.suggestedFilename()).toBe('Markdown-' + title + '.zip')
  // Open the browser's saved ZIP, verifying member CRCs without extracting server-provided paths.
  const files: Record<string, string> = JSON.parse(execFileSync('python3', ['-c', `
import json, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    assert z.testzip() is None
    assert len(z.namelist()) == len(set(z.namelist()))
    print(json.dumps({p:z.read(p).decode('utf-8') for p in z.namelist()}, ensure_ascii=False))
`, await file.path()], { encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 }))
  const manifest: { resolution: string; documents: Row[] } = JSON.parse(files['manifest.json'])
  const rows = manifest.documents
  const diagnostics = rows.reduce((sum, row) => sum + row.diagnostics.length, 0)
  expect(reply.headers()['x-sousarc-diagnostics']).toBe(String(diagnostics))
  expect(Object.keys(files)).toEqual([...rows.flatMap(row => row.source ? [row.markdown, row.source] : [row.markdown]), 'manifest.json'])
  rows.forEach((row, index) => {
    expect(row.markdown).toMatch(/^\d{3}-[\p{L}\p{N}_-]*\.md$/u)
    expect(row.markdown.startsWith(String(index + 1).padStart(3, '0') + '-')).toBe(true)
    expect(typeof row.revision).toBe('string')
  })
  await expect(dialog(page)).toBeHidden()
  await expect(page.getByRole('status').filter({ hasText: 'ダウンロードを開始しました' }))
    .toContainText('文書 ' + rows.length + '件・診断 ' + diagnostics + '件')
  return { files, rows, resolution: manifest.resolution }
}

test.use({ browserName: 'chromium', batchExport: true, viewport: { width: 1440, height: 960 } })

for (const engine of ['chromium', 'firefox', 'webkit'] as const) {
  test(engine + ' で Book 配下の解決済み Markdown と個別指定の原文 ZIP を検証する', async ({ page, library, playwright }) => {
    const catalog = await seedTags(page, library)
    const tag = catalog.entries.find(row => row.scope === 'book')!
    await replaceBody(page, money.key, bodyFunctionFixture())
    // Passkey registration is performed by the Chromium library fixture.
    const browser = await playwright[engine].launch()
    try {
      const tab = await browser.newPage({
        ignoreHTTPSErrors: true, storageState: await page.context().storageState(), viewport: { width: 1280, height: 960 },
      })
      await tab.goto(library.url)
      await expect(article(tab, book.title)).toHaveAttribute('aria-busy', 'false')
      const branch = tree(tab).locator('[data-entry-key="' + book.key + '"]')
      const pages = await branch.locator('[data-kind="page"]').evaluateAll(rows => rows.map(row => row.getAttribute('data-entry-key')))
      expect(pages).toContain(money.key)
      const root = await open(header(tab).getByText(book.title, { exact: true }))
      await expect(root.getByRole('combobox', { name: '起点' })).toHaveValue(book.key)
      await expect(root.getByRole('listitem')).toHaveCount(pages.length + 1)
      await expect(root.getByRole('radio', { name: /解決済み/ })).toBeChecked()
      const resolved = await download(tab, { root: book.key, resolution: 'resolved', strict: false }, book.title)
      expect(resolved.resolution).toBe('resolved')
      expect(resolved.rows.map(row => row.key)).toEqual([book.key, ...pages])
      expect(resolved.rows.every(row => !row.source)).toBe(true)
      const markdown = resolved.files[resolved.rows.find(row => row.key === money.key)!.markdown]
      expect(markdown).toContain('合計は72です。')
      expect(markdown).not.toContain('sum(')

      const custom = await open(entry(tree(tab), book.title))
      await custom.getByRole('radio', { name: '個別に選択' }).check()
      await custom.getByRole('checkbox', { name: 'Page ・ ' + money.title }).check()
      await custom.getByRole('checkbox', { name: 'Tag ・ ' + tag.title }).check()
      await button(custom, money.title + 'を上へ').click()
      await expect(custom.getByRole('listitem').first()).toContainText(money.title)
      await custom.getByRole('radio', { name: /原文/ }).check()
      await expect(custom.getByRole('checkbox', { name: /診断/ })).toBeDisabled()
      const keys = [money.key, book.key, tag.key]
      const source = await download(tab, { keys, resolution: 'source', strict: false }, money.title)
      expect(source.resolution).toBe('source')
      expect(source.rows.map(row => row.key)).toEqual(keys)
      for (const row of source.rows) expect(row.source).toBe(row.markdown.replace(/\.md$/, '.json'))
      expect(source.files[source.rows[0].markdown]).toContain('sum(')
      expect(source.files[source.rows[0].markdown]).not.toContain('合計は72です。')
      expect(JSON.parse(source.files[source.rows[0].source!])).toMatchObject({ schema_version: 14 })
    } finally {
      await browser.close()
    }
  })
}

test('参照切れは厳格時に文書とノードを表示し、通常時は診断付きの ZIP を保存する', async ({ page, library: _ }) => {
  const { source, imported } = await seedReferences(page)
  await replaceBody(page, life.key, { ...source, metadata: { exports: [] } })
  const modal = await open(entry(tree(page), money.title))
  const strict = modal.getByRole('checkbox', { name: /診断/ })
  await strict.check()
  const downloads: string[] = []
  page.on('download', item => downloads.push(item.suggestedFilename()))
  const [reply] = await Promise.all([response(page), submit(page).click()])
  expect(reply.status()).toBe(422)
  expect(reply.request().postDataJSON()).toEqual({ root: money.key, resolution: 'resolved', strict: true })
  for (const text of [money.title, imported, 'missing_export']) await expect(modal.getByRole('alert')).toContainText(text)
  expect(downloads).toEqual([])
  await strict.uncheck()
  await expect(modal.getByRole('alert')).toHaveCount(0)
  const { rows } = await download(page, { root: money.key, resolution: 'resolved', strict: false }, money.title)
  expect(rows[0].diagnostics).toContainEqual({ node_handle: imported, issue: 'missing_export' })
  expect(downloads).toHaveLength(1)
})

test('編集中の子ページを含む出力を防ぎ、個別選択で除外してキャンセルできる', async ({ page, library: _ }) => {
  await entry(tree(page), money.title).dblclick()
  await expect(article(page, money.title)).toBeVisible()
  await edit(page)
  await titleField(page).fill('未保存の題名')
  const modal = await open(entry(tree(page), book.title))
  await expect(modal.getByRole('alert')).toContainText('未保存')
  await expect(submit(page)).toBeDisabled()
  await modal.getByRole('radio', { name: '個別に選択' }).check()
  await expect(submit(page)).toBeEnabled()
  await button(modal, book.title + 'を除外').click()
  await expect(submit(page)).toBeDisabled()
  await button(modal, 'キャンセル').click()
  await expect(modal).toBeHidden()
  await expect(titleField(page)).toHaveValue('未保存の題名')
})

test.describe('一括出力が無効', () => {
  test.use({ batchExport: false })
  test('ツリーと閲覧画面のメニューに一括出力を表示しない', async ({ page, library: _ }) => {
    for (const target of [entry(tree(page), book.title), header(page).getByText(book.title, { exact: true })]) {
      await target.click({ button: 'right' })
      await expect(page.getByRole('menuitem', { name: 'ダウンロード', exact: true })).toBeVisible()
      await expect(command(page)).toHaveCount(0)
      await page.keyboard.press('Escape')
    }
  })
})
