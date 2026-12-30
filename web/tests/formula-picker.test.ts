import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium } from '@playwright/test'
import { build } from 'vite'
import { tablesIn } from '../src/functions/values.ts'
import type { CellFormula, EditableBody } from '../src/reader/types.ts'

const body: EditableBody = JSON.parse(readFileSync(
  new URL('../../crates/ssdf/tests/fixtures/table-functions.json', import.meta.url), 'utf8'))
const direct: EditableBody = JSON.parse(readFileSync(
  new URL('../../crates/ssdf/tests/fixtures/direct-inputs.json', import.meta.url), 'utf8'))
const stored: CellFormula = {
  language_version: 4, source: 'selected().text()\r\n', input: {
    kind: 'retrieve', document: '01900123-4567-7000-8000-000000000002', basis: 'a'.repeat(64),
    target: { kind: 'range', parent: 'Cell000009A', start: { key: 'Cell000008A', offset: 0 },
      end: { key: 'Cell000008A', offset: 3 } },
  },
}
const legacy = tablesIn(body)[1].body.rows[1].cols[2]
assert.equal(legacy.type, 'function_cell')
legacy.formula.source = '1\r\n+2'

// Mount the dialog, without a document session, server or calculation worker.
test('formula dialog insertion and picker state', {
  skip: existsSync(chromium.executablePath()) ? false : 'Chromium is not installed',
}, async t => {
  const entry = 'formula-picker-fixture'
  const bundle = await build({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, logLevel: 'silent',
    define: { 'process.env.NODE_ENV': '"production"' },
    build: { write: false, lib: { entry, name: 'Picker', formats: ['iife'] } },
    plugins: [{
      name: entry,
      resolveId(id) { return id.endsWith('/' + entry) ? '\0' + entry : undefined },
      load(id) {
        if (id.endsWith('/functions/useFormulaResults.ts')) return `
          export const useFormulaResults = (_, key, source) => ({
            languageVersion: source?.includes('selected()') ? 4 : 1, results: { [key]: { kind: 'number', text: '3' } }
          })
        `
        if (id.endsWith('/src/wasm.ts')) return 'export const rangeBasis = async () => window.basis'
        if (id.endsWith('/editor/LinkSearch.tsx')) return `
          import { createElement } from 'react'
          export const LinkSearch = ({ onSelect }) => createElement('button', {
            type: 'button', onClick: () => onSelect({ key: '01900123-4567-7000-8000-000000000002' })
          }, '人物の資料')
        `
        if (id.endsWith('/references/sources.ts')) return `
          export const readReferenceSource = async () => (${JSON.stringify(body)})
        `
        if (id.endsWith('/reader/DocumentContent.tsx')) return 'export const DocumentContent = () => null, FormulaContent = () => null, renderInline = () => null'
        if (id.endsWith('/references/ReferenceView.tsx')) return 'export const ReferenceProvider = () => null, ReferenceView = () => null, useReferences = () => null'
        if (id !== '\0' + entry) return
        return `
          import { createElement } from 'react'
          import { createRoot } from 'react-dom/client'
          import { EditorState, NodeSelection } from 'prosemirror-state'
          import { FormulaDialog } from '/src/editor/FormulaDialog.tsx'
          import { bodyToDoc, functionPositions } from '/src/editor/adapter.ts'
          import { functionTarget } from '/src/editor/functionCells.ts'
          import { cellStartSelection } from '/src/editor/tableCellContent.ts'
          import { Toolbar } from '/src/editor/Toolbar.tsx'
          const root = createRoot(document.querySelector('main'))
          const direct = ${JSON.stringify(direct)}
          window.toolbar = key => {
            const doc = bodyToDoc(direct)
            const state = EditorState.create({ doc, selection: NodeSelection.create(doc, functionPositions(doc).get(key)) })
            root.render(createElement(Toolbar, { state, title: '本文', active: true, overlay: null,
              onReference(action) { document.body.dataset.action = action } }))
          }
          window.edit = formula => {
            const body = ${JSON.stringify(body)}
            if (formula) {
              body.schema_version = 15
              body['doc-root'].children.find(n => n.type === 'table' && n.header.metadata.key === 'report0000A')
                .body.rows[1].cols[2].formula = formula
            }
            const doc = bodyToDoc(body)
            let selection
            doc.descendants((node, pos) => {
              if (node.attrs.key === 'legacyRef0A') selection = cellStartSelection(doc, pos)
            })
            const request = functionTarget(EditorState.create({ doc, selection }))
            root.render(createElement(FormulaDialog, { key: String(!!formula), request, close() {},
              apply(command) {
                command(request.state, tr => {
                  document.body.dataset.saved = JSON.stringify(tr.doc.nodeAt(request.at).attrs.formula)
                })
              } }))
          }
          window.edit()
        `
      },
    }],
  })
  const result = Array.isArray(bundle) ? bundle[0] : bundle
  assert.ok('output' in result)
  const browser = await chromium.launch({ executablePath: chromium.executablePath() })
  t.after(() => browser.close())
  const page = await browser.newPage()
  let pageErrors = 0
  page.on('pageerror', () => { pageErrors++ })
  t.after(() => assert.equal(pageErrors, 0))
  t.beforeEach(async () => {
    await page.goto('about:blank')
    await page.setContent('<main></main>')
    await page.addScriptTag({ content: result.output[0].code })
  })
  const select = (name: string) => page.getByRole('combobox', { name, exact: true })
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  const field = page.getByRole('textbox', { name: '式', exact: true })
  const source = select('参照する表')
  const term = page.getByRole('textbox', { name: '検索語', exact: true })

  await t.test('selecting a token after CRLF replaces exactly that token', async () => {
    assert.equal(await field.inputValue(), '1\n+2')
    const confirm = page.getByRole('button', { name: '確定', exact: true })
    assert.ok(await confirm.isDisabled())
    await field.evaluate(el => (el as HTMLTextAreaElement).setSelectionRange(3, 4))
    await click('行番号')
    assert.equal(await field.inputValue(), '1\n+row_index()')
    assert.ok(await confirm.isEnabled())
  })

  await t.test('selecting an external cell keeps the expression, cancels a re-selection and removes only the input', async () => {
    await click('外部入力を選ぶ')
    await select('入力方法').selectOption('retrieve')
    await click('人物の資料')
    await select('対象の種類').selectOption('cell')
    await select('表').selectOption('people0000A')
    await page.getByRole('button', { name: /^2行 2列/ }).click()
    await click('この入力を使う')
    assert.equal(await field.inputValue(), '1\n+2')
    await click('外部入力を選び直す')
    assert.equal(await select('対象の種類').inputValue(), 'cell')
    await page.keyboard.press('Escape')
    await field.selectText()
    await click('数値を挿入')
    assert.equal(await field.inputValue(), 'selected().number()')
    await click('入力を解除')
    assert.equal(await field.inputValue(), 'selected().number()')
    assert.ok(await page.getByRole('button', { name: '外部入力を選ぶ' }).isVisible())
  })

  await t.test('a range must pass its basis check before acceptance and reselecting it is a no-op', async () => {
    await page.evaluate(`window.basis = 'b'.repeat(64); window.edit(${JSON.stringify(stored)})`)
    await click('外部入力を選び直す')
    await page.getByText(/文中の範囲を確認できません/).waitFor()
    assert.ok(await page.getByRole('button', { name: 'この入力を使う' }).isDisabled())
    await page.keyboard.press('Escape')
    await page.evaluate("window.basis = 'a'.repeat(64)")
    await click('外部入力を選び直す')
    await click('この入力を使う')
    assert.ok(await page.getByRole('button', { name: '確定', exact: true }).isDisabled())
  })

  await t.test('changing just the input preserves the exact stored expression including CRLF', async () => {
    await page.evaluate(`window.edit(${JSON.stringify(stored)})`)
    await field.evaluate(el => (el as HTMLTextAreaElement).setSelectionRange(0, 'selected().text()'.length))
    await click('外部入力を選び直す')
    await select('対象の種類').selectOption('cell')
    await select('表').selectOption('people0000A')
    await page.getByRole('button', { name: /^2行 1列/ }).click()
    await click('この入力を使う')
    await click('文字列を挿入')
    assert.equal(await field.inputValue(), 'selected().text()\n')
    assert.equal(await field.evaluate(el => document.activeElement === el), true)
    await click('確定')
    const saved = JSON.parse((await page.locator('body').getAttribute('data-saved'))!)
    assert.equal(saved.input.target.kind, 'cell')
    assert.equal(saved.source, stored.source)
  })

  await t.test('direct inputs can refresh without enabling standalone reference edits', async () => {
    await page.evaluate("window.toolbar('result0000A')")
    await page.getByRole('tab', { name: '参照', exact: true }).click()
    for (const key of ['result0000A', 'output0000A', 'output0001A']) {
      await page.evaluate(`window.toolbar('${key}')`)
      for (const name of ['元を開く', '変更', '解除']) {
        assert.ok(await page.getByRole('button', { name, exact: true }).isDisabled())
      }
      assert.ok(await page.getByRole('button', { name: '再取得', exact: true }).isEnabled())
      await click('再取得')
      assert.equal(await page.locator('body').getAttribute('data-action'), 'refresh')
    }
  })

  await t.test('legacy cell references keep numeric access but drop relative addressing', async () => {
    await select('指定方法').selectOption('offset')
    await select('取り出し方').selectOption('number')
    await source.selectOption('people0000A')
    await click('データ1行目・2列目 (0, 1) 24')
    await field.selectText()
    await click('式に挿入')
    assert.equal(await field.inputValue(), 'cell_ref(table("people0000A"), 0, 1).number()')
  })

  await t.test('a literal search term preserves line breaks', async () => {
    await click('条件検索')
    await term.fill('Be\nryl')
    assert.equal(await term.inputValue(), 'Be\nryl')
    await source.selectOption('people0000A')
    assert.equal(await term.inputValue(), 'Be\nryl')
    await click('列見出し 1 名前')
    await click('列見出し 2 年齢')
    await select('検索列の指定').selectOption('name')
    await select('結果列の指定').selectOption('name')
    await field.selectText()
    await click('式に挿入')
    assert.equal(await field.inputValue(), 'lookup_row(table("people0000A"), "名前", "Be\\nryl", "年齢").text()')
    await select('検索方向').selectOption('column')
    assert.equal(await term.inputValue(), 'Be\nryl')
    assert.equal(await page.getByRole('textbox', { name: '検索行番号' }).inputValue(), '')
  })

  await t.test('column lookup inserts both row names and an escaped regex', async () => {
    await click('条件検索')
    await source.selectOption('people0000A')
    await select('検索方向').selectOption('column')
    await click('データ1行目・2列目 (0, 1) 24')
    await click('データ2行目・2列目 (1, 1) 18')
    await select('検索行の指定').selectOption('row_name')
    await select('結果行の指定').selectOption('row_name')
    await select('照合方法').selectOption('regex')
    await term.fill(String.raw`^2\d$`)
    await field.selectText()
    await click('式に挿入')
    assert.equal(await field.inputValue(),
      String.raw`lookup_column(table("people0000A"), row_name("Beryl"), "^2\\d$", row_name("Mica"), "regex").text()`)
  })

  await t.test('a cell chosen as the term survives a change of search table', async () => {
    await click('条件検索')
    await select('検索方向').selectOption('column')
    await select('取り出し方').selectOption('number')
    await select('未一致時の代替の指定').selectOption('expression')
    await page.getByRole('textbox', { name: '未一致時の代替', exact: true }).fill('42')
    const row = page.getByRole('textbox', { name: '検索行番号' })
    await row.fill('2')
    await click('検索語をセルから選ぶ')
    await select('検索語を読む表').selectOption('people0000A')
    await click('データ1行目・2列目 (0, 1) 24')
    const needle = 'cell_ref(table("people0000A"), 0, 1).text()'
    assert.equal(await term.inputValue(), needle)
    assert.equal(await source.inputValue(), 'report0000A')
    assert.equal(await row.inputValue(), '2')
    await source.selectOption('people0000A')
    assert.equal(await term.inputValue(), needle)
    assert.equal(await select('検索方向').inputValue(), 'column')
    assert.equal(await row.inputValue(), '')
    await click('データ1行目・2列目 (0, 1) 24')
    await click('データ2行目・2列目 (1, 1) 18')
    await field.selectText()
    await click('式に挿入')
    assert.equal(await field.inputValue(),
      'if_missing(lookup_column(table("people0000A"), 0, ' + needle + ', 1).number(), 42)')
  })

  await t.test('changing tables clears the old range without changing the statistic', async () => {
    await click('集計')
    await select('集計方法').selectOption('average')
    await select('集計範囲').selectOption('row')
    await page.getByRole('textbox', { name: '行番号' }).fill('3')
    await source.selectOption('people0000A')
    assert.equal(await select('集計方法').inputValue(), 'average')
    assert.equal(await select('集計範囲').inputValue(), 'row')
    assert.equal(await page.getByRole('textbox', { name: '行番号' }).inputValue(), '')
    await click('データ2行目・2列目 (1, 1) 18')
    await field.selectText()
    await click('式に挿入')
    assert.equal(await field.inputValue(), 'average(row(table("people0000A"), 1))')
  })
})
