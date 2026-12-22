import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'vite'
import type { EditableBody } from '../src/reader/types.ts'

const documentKey = '01900123-4567-7000-8000-000000000001'
const source = '01900123-4567-7000-8000-000000000002'
function fixture(name: string): EditableBody {
  return JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/' + name + '.json', import.meta.url), 'utf8'))
}

// Mount only the rendering components. Use the real worker and SSDF resolver,
// substituting the authorized source response at the browser's network boundary.
test('v13 inline displays, dependent formulas and trial expressions share checked source versions', {
  skip: !existsSync(chromium.executablePath()) ? 'Chromium is not installed'
    : !existsSync(new URL('../src/generated/sousarc_ssdf_bg.wasm', import.meta.url)) ? 'Requires build:wasm' : false,
}, async t => {
  const body = fixture('linked-inputs')
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom', logLevel: 'error',
    cacheDir: 'node_modules/.vite-linked-inputs',
    server: { host: '127.0.0.1', port: 0, ws: false },
    plugins: [{
      name: 'linked-inputs',
      resolveId(id) { return id === 'linked-inputs' ? '\0' + id : undefined },
      load(id) {
        if (id !== '\0linked-inputs') return
        return `
          import { createElement as h } from 'react'
          import { createRoot } from 'react-dom/client'
          import { DocumentContent, FormulaContent } from '/src/reader/DocumentContent.tsx'
          import { LibraryRefresh } from '/src/reader/useResource.ts'
          import { ReferenceProvider, ReferenceView } from '/src/references/ReferenceView.tsx'
          import { useFormulaResults } from '/src/functions/useFormulaResults.ts'
          import { reportSource } from '/src/references/observations.ts'
          const root = createRoot(document.querySelector('main'))
          const body = ${JSON.stringify(body)}
          const documentKey = '${documentKey}'
          const props = { body, tabId: 1, documentKey, onDocumentLink(...args) { document.body.dataset.link = JSON.stringify(args) } }
          function Trial({ source }) {
            const cellKey = 'result0000A'
            const evaluation = useFormulaResults(body, cellKey, source)
            return h('output', { 'data-version': evaluation.languageVersion }, h(FormulaContent, { cellKey, evaluation }))
          }
          window.read = (archivePreview, value = body) => root.render(h(DocumentContent, { ...props, body: value, archivePreview }))
          window.draft = (saved, source) => root.render(h(LibraryRefresh.Provider, { value: saved },
            h(ReferenceProvider, { ...props, draft: true },
              h(ReferenceView, { node: body['doc-root'].children[0].children[1] }), h(Trial, { source }))))
          window.revoke = () => reportSource('${source}')
          window.original = () => body
          window.read(true)
        `
      },
      configureServer(vite) {
        vite.middlewares.use((request, response, next) => {
          if (request.url !== '/') return next()
          response.setHeader('Content-Type', 'text/html; charset=utf-8')
          response.end('<!doctype html><main></main><script type="module" src="/@id/linked-inputs"></script>')
        })
      },
    }],
  })
  t.after(() => server.close())
  await server.listen()
  const browser = await chromium.launch({ executablePath: chromium.executablePath() })
  t.after(() => browser.close())
  const page = await browser.newPage()
  const errors: string[] = []
  page.on('pageerror', error => errors.push(error.message))
  let supplied = fixture('table-functions')
  supplied.schema_version = 13
  supplied.metadata!.exports![0].target = { kind: 'cell', table: 'report0000A', key: 'totalCell0A' }
  let reads = 0, checks = 0
  let denied = false
  let checkStatus = 200
  await page.route('**/api/v1/reference-sources', async route => {
    const request = route.request().postDataJSON()
    if (request.check) {
      checks++
      assert.deepEqual(request.check, { [source]: String(reads) })
      await route.fulfill({ status: checkStatus, json: { sources: [] } })
    } else {
      assert.deepEqual(request.keys, [source])
      reads++
      const value = denied ? { key: source } : { key: source, body: supplied, title: '集計元', version: String(reads) }
      await route.fulfill({ json: { sources: [value] } })
    }
  })
  await page.goto(server.resolvedUrls!.local[0])
  const result = page.locator('td').last()
  await expect(page.getByText('［輸入］', { exact: true })).toHaveCount(2)
  await expect(result).toContainText('未解決')
  // A direct input can be inspected before applying the archive. It must
  // neither fetch the source nor suppress an unrelated local result.
  const transfer = fixture('direct-inputs')
  const block = transfer['doc-root'].children[2]
  assert.equal(block.type, 'block_function')
  block.outputs[0].name = '元データ'
  block.outputs.push({ key: 'output0002A', name: '別計算', kind: 'number',
    formula: { language_version: 1, source: '1 + 2' } })
  await page.evaluate(`window.read(true, ${JSON.stringify(transfer)})`)
  await expect(page.locator('[data-anchor="output0002A"]')).toHaveText('3')
  await expect(result).toHaveText('［取寄］selected().inner()')
  await result.getByRole('button', { name: '取寄の指定' }).click()
  await expect(result).toContainText('Cell000012A')
  await expect(page.locator('.formula-error')).toHaveCount(0)
  assert.equal(reads, 0)
  await page.evaluate('window.read(false)')
  const paragraph = page.locator('p span[data-anchor="inline0000A"][data-reference="import"]')
  const input = page.locator('td [data-reference-key="lookup0000A"]')
  const refresh = () => paragraph.getByRole('button', { name: '再取得' }).click()
  await expect(paragraph.locator('.reference-content')).toHaveText('72')
  await expect(input.locator('.reference-content')).toHaveText('72')
  await expect(result).toHaveText('73')
  assert.equal(reads, 1)
  assert.ok(checks >= 1)
  await paragraph.getByRole('button', { name: '元を開く' }).click()
  await expect(page.locator('body')).toHaveAttribute('data-link',
    JSON.stringify([source, 'report0000A', { target: 'source', returnTo: 'inline0000A' }]))

  supplied = JSON.parse(JSON.stringify(supplied).replace('"text":"24"', '"text":"25"'))
  await refresh()
  await expect(paragraph.locator('.reference-content')).toHaveText('73')
  await expect(input.locator('.reference-content')).toHaveText('73')
  await expect(result).toHaveText('74')
  assert.equal(reads, 2)
  const updated = structuredClone(supplied)
  supplied.metadata!.exports![0].target = { kind: 'table', key: 'report0000A' }
  await refresh()
  await expect(paragraph).toContainText('参照の種類')
  await expect(result).toContainText('参照の種類')
  supplied.metadata!.exports = []
  await refresh()
  await expect(input).toContainText('輸出が見つかりません')
  await expect(result).toContainText('輸出が見つかりません')

  // The inline path and .inner() both preserve the source's link, ruby and image.
  supplied = fixture('functions')
  supplied.schema_version = 13
  supplied.metadata!.exports = [{ ...updated.metadata!.exports![0],
    target: { kind: 'cell', table: 'other00000A', key: 'copied0000A' } }]
  const rich = structuredClone(body)
  const table = rich['doc-root'].children[1]
  assert.equal(table.type, 'table')
  const cell = table.body.rows[0].cols[1]
  assert.equal(cell.type, 'function_cell')
  cell.formula.source = 'cell_offset(0, -1).inner()'
  const image = '/api/v1/images/01900123-4567-7000-8000-000000000020'
  await page.route('**' + image, route => route.fulfill({ contentType: 'image/svg+xml',
    body: '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>' }))
  await page.evaluate(`window.read(false, ${JSON.stringify(rich)})`)
  for (const location of [paragraph, input, result]) {
    await expect(location.locator('a ruby rt')).toHaveText('ほくこう')
    await expect(location.locator('a')).toHaveAttribute('href', 'https://example.org/')
    await expect(location.getByRole('img', { name: '帆船' })).toHaveAttribute('src', image)
  }
  const line = rich['doc-root'].children[0]
  assert.equal(line.type, 'paragraph')
  const node = line.children[1]
  assert.equal(node.type, 'inline_reference')
  node.ref = { kind: 'retrieve', document: source, basis: '0'.repeat(64), target: { kind: 'range', parent: 'placeCell0A',
    start: { key: 'placeLink0A', offset: 0 }, end: { key: 'placeIcon0A', offset: 1 } } }
  await page.evaluate(`window.read(false, ${JSON.stringify(rich)})`)
  const range = page.locator('[data-reference="retrieve"]')
  await expect(range).toContainText('再選択')
  await expect(range.locator('ruby, img')).toHaveCount(0)

  supplied = updated
  const trial = (saved: number, expression: string) => page.evaluate(`window.draft(${saved}, ${JSON.stringify(expression)})`)
  const output = page.locator('output')
  await trial(0, 'sum(column(self, 0))')
  await expect(output).toHaveText('73')
  await expect(output).toHaveAttribute('data-version', '2')
  await expect(page.locator('.reference-content')).toHaveText('73')
  const before = reads
  await trial(0, 'cell_offset(0, -1).number() + 2')
  await expect(output).toHaveText('75')
  assert.equal(reads, before)
  supplied = JSON.parse(JSON.stringify(supplied).replace('"text":"25"', '"text":"24"'))
  await trial(1, 'cell_offset(0, -1).number() + 2')
  await expect(output).toHaveText('74')
  await expect(page.locator('.reference-content')).toHaveText('72')
  assert.equal(reads, before + 1)
  await page.evaluate('window.revoke()')
  await expect(output).toHaveText('再計算できません')
  await expect(page.locator('.reference-content')).toHaveText('参照先を利用できません')
  denied = true
  await trial(2, 'sum(column(self, 0))')
  await expect(output).toContainText('参照先を利用できません')
  denied = false
  await trial(3, 'sum(column(self, 0))')
  await expect(output).toHaveText('72')
  await expect(page.locator('.reference-content')).toHaveText('72')
  checkStatus = 409
  await trial(3, 'sum(column(self, 0)) + 1')
  await expect(output).toHaveText('再計算できません')
  await expect(page.locator('.reference-content')).toHaveText('参照先を利用できません')
  checkStatus = 200
  await trial(4, 'sum(column(self, 0))')
  await expect(output).toHaveText('72')
  await expect(page.locator('.reference-content')).toHaveText('72')
  checkStatus = 401
  await trial(4, 'sum(column(self, 0)) + 1')
  await expect(output).toHaveText('再計算できません')
  await expect(page.locator('.reference-view')).toHaveCount(0)
  await expect(page.locator('main')).not.toContainText('72')
  assert.deepEqual(await page.evaluate('window.original()'), body)
  assert.deepEqual(errors, [])
})
