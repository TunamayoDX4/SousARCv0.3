import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { createServer } from 'vite'
import { documentMenu, readerTableDetails, type MenuActions, type MenuTarget } from '../src/reader/documentMenu.ts'
import { tableDetailsIssue, type TableDetails } from '../src/reader/tableDetails.ts'
import type { DocumentBody, TableCell, TableNode } from '../src/reader/types.ts'

const details: TableDetails = {
  id: 'moon_1', displayName: '月の名前', description: '観測用\nの呼び名', headerPosition: 'first_row',
}

test('table detail fields enforce the v9 optional metadata contract', () => {
  const other = new Set(['moon_2'])
  const issue = (updates: Partial<TableDetails>, nameUnits = 60, descriptionUnits = 300) =>
    tableDetailsIssue({ ...details, ...updates }, nameUnits, descriptionUnits, other)
  assert.equal(issue({}), '')
  assert.equal(issue({ id: '', displayName: '', description: '' }, 0, 0), '')
  assert.equal(issue({ id: 'MOON_2' }), '')
  for (const id of ['moon_2', '月', 'foo bar', 'a'.repeat(33), 'foo\t']) assert.ok(issue({ id }))
  for (const displayName of ['　 ', 'name\nname', 'name\u2028name', 'name\t', '\u0000']) assert.ok(issue({ displayName }))
  for (const description of ['　 ', '\n\t', 'name\u0000', 'name\u007f']) assert.ok(issue({ description }))
  assert.equal(issue({ description: 'name\tvalue\nsecond' }), '')
  assert.ok(issue({}, 61))
  assert.ok(issue({}, 60, 301))
})

test('the reader menu exposes read-only details for a table hit', () => {
  const element = { closest: mock.fn(() => ({ dataset: {
    tableId: details.id, tableName: details.displayName, tableDescription: details.description,
    tableHeaderPosition: details.headerPosition,
  } })) } as unknown as Element
  assert.deepEqual(readerTableDetails(element), details)
  assert.deepEqual(readerTableDetails({ closest: () => ({ dataset: {} }) } as unknown as Element),
    { id: '', displayName: '', description: '', headerPosition: 'none' })
  assert.equal(readerTableDetails({ closest: () => null } as unknown as Element), undefined)
  const noop = () => {}
  const show = mock.fn<(details: TableDetails) => void>()
  const actions: MenuActions = { permissions: null, navigate: noop, split: () => false, create: noop,
    link: noop, clip: noop, remove: noop, transfer: noop, trash: noop, tableDetails: show }
  const target: MenuTarget = { area: 'document', sourceId: 1, workshop: null, book: null, entry: null, tableDetails: details }
  const item = documentMenu(target, actions).find(item => item.kind === 'action' && item.id === 'reader.table-details')
  assert.ok(item?.kind === 'action' && !item.disabled)
  assert.equal(item.label, '表の詳細')
  item.run()
  assert.deepEqual(show.mock.calls[0].arguments, [details])
  for (const outside of [{ ...target, tableDetails: undefined }, { ...target, area: 'tree' as const }]) {
    assert.ok(!documentMenu(outside, actions).some(item => item.kind === 'action' && item.id === 'reader.table-details'))
  }
})

test('v9 reader renders inline content in real cells and links their headers', async t => {
  const cell = (text: string): TableCell => ({ type: 'table_cell', children: [{ type: 'text', text }] })
  const dummy = { type: 'dummy' as const, count: 1 }
  const anchor = 'AAAAAAAAAAE'
  const table: TableNode = {
    type: 'table', header: {
      metadata: { key: anchor, id: details.id, display_name: details.displayName, description: details.description },
      settings: { header_position: 'first_row' },
    },
    body: { rows: [
      { type: 'table_row', cols: [{ ...cell('見出し'), colspan: 2 }, dummy] },
      { type: 'table_row', cols: [
        { ...cell('段落1'), rowspan: 2, children: [...cell('段落1').children,
          { type: 'text', text: '\n' },
          { type: 'strong', children: [{ type: 'text', text: '段落2' }] }] },
        { type: 'table_cell', children: [{ type: 'inline_image', image_key: '019b2a41-72c4-7000-8000-123456789abc',
          alt: 'セル画像', element_description: '画像の説明', viewer_enabled: false }] },
      ] },
      { type: 'table_row', cols: [dummy, cell('右下')] },
    ] },
  }
  const body: DocumentBody = { schema_version: 9, 'doc-root': {
    type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' },
    children: [table, { type: 'table', header: { metadata: { key: 'AAAAAAAAAAI' }, settings: {} }, body: { rows: [] } }],
  } }
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom',
    server: { middlewareMode: true, ws: false },
  })
  t.after(() => server.close())
  const { DocumentContent } = await server.ssrLoadModule('/src/reader/DocumentContent.tsx') as
    typeof import('../src/reader/DocumentContent.tsx')
  const markup = renderToStaticMarkup(createElement(DocumentContent, { body, tabId: 7 }))
  assert.match(markup, /data-anchor="AAAAAAAAAAE" data-table-id="moon_1" data-table-name="月の名前"/)
  assert.match(markup, /<caption>月の名前<\/caption><thead><tr><th[^>]+colSpan="2"[^>]+scope="col">見出し<\/th><\/tr><\/thead>/)
  assert.match(markup, /<td[^>]+rowSpan="2"[^>]+headers="reader-anchor-7-AAAAAAAAAAE-header-0-0">段落1<br\/><strong>段落2<\/strong><\/td>/)
  assert.match(markup, /<td\b[^>]*><span class="reader-inline-image"><img[^>]+alt="セル画像"[^>]*\/>/)
  assert.doesNotMatch(markup, /<(?:p|figure|figcaption)\b/)
  assert.doesNotMatch(markup, />画像の説明</)
  assert.equal(markup.match(/<td\b/g)?.length, 3)
  assert.match(markup, /<table data-header-position="none"><tbody><\/tbody><\/table>/)
})
