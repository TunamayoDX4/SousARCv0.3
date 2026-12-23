import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { aggregateExpression, coordinate, intersects, lookupExpression, pickerTable,
  type Aggregate, type Lookup, type Scope } from '../src/functions/tableExpressions.ts'
import { tablesIn } from '../src/functions/values.ts'
import { cellLabel, referenceExpression, type Inputs } from '../src/functions/references.ts'
import type { EditableBody } from '../src/reader/types.ts'

function fixture() {
  const body: EditableBody = JSON.parse(readFileSync(
    new URL('../../crates/ssdf/tests/fixtures/table-functions.json', import.meta.url), 'utf8'))
  return tablesIn(body)
}
const [people, report] = fixture()
const current = { tableKey: report.header.metadata.key, slot: { row: 0, col: 0, rowspan: 1, colspan: 1 } }
const table = pickerTable(people, current)
function expected(key: string) {
  const cell = report.body.rows.flatMap(row => row.cols).find(cell => cell.type === 'function_cell' && cell.key === key)
  assert.equal(cell?.type, 'function_cell')
  return cell.formula.source
}
const lookup: Lookup = { direction: 'row', search: '0', result: '1', searchBy: 'index', resultBy: 'index',
  term: { kind: 'text', value: 'Beryl' }, match: 'exact', duplicates: 'first', access: 'text' }
const text = (value: string) => ({ kind: 'text' as const, value })
const fallback = text('未登録')

test('lookup arguments reproduce both directions, offsets, named positions and optional modes in the shared document', () => {
  const cases: [string, Partial<Lookup>][] = [
    ['lookupRow0A', { searchBy: 'name', term: text('Ber'), resultBy: 'offset', match: 'prefix', access: 'number' }],
    ['lookupCol0A', { direction: 'column', term: text('24') }],
    ['lookupOne0A', { resultBy: 'name', duplicates: 'unique', access: 'inner' }],
    ['alternate0A', { term: text('Kai'), result: '2', resultBy: 'name', fallback }],
    ['emptyText0A', { term: text('Mica'), result: '2', fallback }],
  ]
  for (const [key, options] of cases) assert.equal(lookupExpression(table, { ...lookup, ...options }).expression, expected(key))
})

test('lookup keeps empty strings, whitespace and expressions distinct from missing inputs', () => {
  const source = (options: Partial<Lookup>) => lookupExpression(table, { ...lookup, ...options }).expression
  const empty = { kind: 'empty' as const, value: '' }
  assert.equal(source({ term: text('') }), undefined)
  assert.equal(source({ term: empty, fallback: empty }),
    'if_missing(lookup_row(table("people0000A"), 0, "", 1).text(), "")')
  assert.equal(source({ term: text(' "月"\n\\ ') }), String.raw`lookup_row(table("people0000A"), 0, " \"月\"\n\\ ", 1).text()`)
  assert.equal(source({ term: text('\t') }), undefined)
  assert.equal(source({ search: '2', resultBy: 'offset', access: 'number',
    term: { kind: 'expression', value: 'cell_offset(0, -1).text()' }, fallback: { kind: 'expression', value: '0' } }),
    'if_missing(lookup_row(table("people0000A"), 2, cell_offset(0, -1).text(), offset(-1)).number(), 0)')
  assert.equal(source({ access: 'inner', fallback }), undefined)
  assert.equal(source({ fallback: { kind: 'expression', value: ' ' } }), undefined)
  for (const bad of ['', ' ', '-1', '2.1', '1e0', '3', '0x1']) {
    assert.equal(coordinate(bad, 3), undefined)
    assert.equal(source({ result: bad }), undefined)
  }
})

test('regex escaping and explicit row names keep their separate meanings', () => {
  const [copy] = fixture()
  const byName: Lookup = { ...lookup, direction: 'column', searchBy: 'row_name', resultBy: 'row_name', term: text('24') }
  const source = (options: Partial<Lookup> = {}) => lookupExpression(pickerTable(copy, current), { ...byName, ...options }).expression
  assert.equal(source(), 'lookup_column(table("people0000A"), row_name("Beryl"), "24", row_name("Mica")).text()')
  assert.equal(source({ match: 'regex', term: text(String.raw`^2\d$`), duplicates: 'unique', resultBy: 'offset' }),
    String.raw`lookup_column(table("people0000A"), row_name("Beryl"), "^2\\d$", offset(1), "regex", "unique").text()`)
  assert.equal(source({ direction: 'row' }), undefined)
  const rows = copy.body.rows
  const first = rows[1].cols[0], other = rows[3].cols[0]
  assert.equal(first.type, 'table_cell')
  assert.equal(other.type, 'table_cell')
  other.children = first.children
  assert.equal(source(), undefined)
  other.children = []
  first.children = []
  assert.equal(source(), undefined)
  first.children = [{ type: 'text', key: 'row', text: '"月"' }]
  assert.equal(source({ resultBy: 'index' }), String.raw`lookup_column(table("people0000A"), row_name("\"月\""), "24", 1).text()`)
  first.rowspan = 2
  rows[2].cols[0] = { type: 'dummy', count: 1 }
  assert.equal(source(), undefined)
})

test('row names require a resolved label and exclude the edited first column', () => {
  const [copy] = fixture()
  const picker = pickerTable(copy, current)
  const cell = picker.grid.at(1, 0)!.cell
  assert.equal(cell.type, 'table_cell')
  cell.children = [{ type: 'inline_reference', key: 'row', ref: { kind: 'import', document: 'source', export_id: 'field' } }]
  const byName: Lookup = { ...lookup, direction: 'column', searchBy: 'row_name', term: text('24') }
  const source = (text: string, table = picker) => lookupExpression({
    ...table, inputs: new Map([['row', [{ type: 'text', key: 'name', text }]]]),
  }, byName).expression
  assert.equal(lookupExpression(picker, byName).expression, undefined)
  assert.equal(source('Mica'), undefined)
  assert.equal(source('Beryl'), 'lookup_column(table("people0000A"), row_name("Beryl"), "24", 1).text()')
  assert.equal(source('Beryl', pickerTable(copy, {
    tableKey: copy.header.metadata.key, slot: { row: 3, col: 0, rowspan: 1, colspan: 1 },
  })), undefined)
})

test('row names follow first-column headers and only unambiguous headers can name an axis', () => {
  const [copy] = fixture()
  copy.header.settings.header_position = 'first_column'
  const row = { ...lookup, direction: 'column' as const, searchBy: 'name' as const, resultBy: 'name' as const }
  const source = () => lookupExpression(pickerTable(copy, current), row).expression
  assert.equal(source(), 'lookup_column(table("people0000A"), "名前", "Beryl", "Beryl").text()')
  const first = copy.body.rows[0].cols[0], next = copy.body.rows[1].cols[0]
  assert.equal(first.type, 'table_cell')
  assert.equal(next.type, 'table_cell')
  next.children = first.children
  assert.equal(source(), undefined)
  next.children = []
  assert.equal(source(), undefined)
  first.rowspan = 2
  copy.body.rows[1].cols[0] = { type: 'dummy', count: 1 }
  assert.equal(source(), undefined)
  assert.equal(lookupExpression(pickerTable(copy, current), { ...lookup, direction: 'column' }).expression,
    'lookup_column(table("people0000A"), 0, "Beryl", 1).text()')
})

test('a linked header needs a checked and unique label for cell, lookup and aggregate expressions', () => {
  const picker = pickerTable(fixture()[0], current)
  const cell = picker.grid.at(0, 1)!.cell
  assert.equal(cell.type, 'table_cell')
  cell.children = [{ type: 'inline_reference', key: 'name', ref: { kind: 'import', document: 'source', export_id: 'field' } }]
  const inputs = (text: string): Inputs => new Map([['name', [
    { type: 'strong', key: 'strong', children: [{ type: 'text', key: 'text', text }] },
  ]]])
  const names = (inputs?: Inputs) => [
    referenceExpression(picker.header, picker.grid, picker.grid.at(1, 1)!, current, 'name', 'number', inputs),
    lookupExpression({ ...picker, inputs }, { ...lookup, resultBy: 'name' }).expression,
    aggregateExpression({ ...picker, inputs }, 'sum', 'column', { row: '', col: '1', endRow: '', endCol: '' }, 'name').expression,
  ]
  assert.equal(cellLabel(cell.children), undefined)
  assert.deepEqual(names(), [null, undefined, undefined])
  assert.deepEqual(names(inputs('名前')), [null, undefined, undefined])
  assert.deepEqual(names(inputs('年齢')), [
    'cell_ref(table("people0000A"), 0, "年齢").number()',
    'lookup_row(table("people0000A"), 0, "Beryl", "年齢").text()',
    'sum(column(table("people0000A"), "年齢"))',
  ])
  assert.equal(cell.children[0].type, 'inline_reference')
})

const corners = { row: '2', col: '1', endRow: '0', endCol: '1' }
test('the six aggregate snippets match the fixture, including reversed rectangles', () => {
  const cases: [string, Aggregate, Scope, Partial<typeof corners>][] = [
    ['totalCell0A', 'sum', 'column', {}], ['meanValue0A', 'average', 'range', { row: '1' }],
    ['highValue0A', 'max', 'row', {}], ['lowValue00A', 'min', 'column', {}],
    ['numCount00A', 'count', 'column', {}], ['allCount00A', 'counta', 'range', { col: '2', endCol: '0' }],
  ]
  for (const [key, op, scope, change] of cases) {
    const draft = aggregateExpression(table, op, scope, { ...corners, ...change }, op === 'sum' ? 'name' : 'index')
    assert.equal(draft.expression, expected(key))
  }
  assert.equal(aggregateExpression(table, 'sum', 'range', { ...corners, row: '3' }, 'index').expression, undefined)
  assert.equal(aggregateExpression(table, 'sum', 'above', corners, 'index').expression, undefined)
})

test('an intersection with even the far corner of the editing cell blocks insertion, excluding the header', () => {
  const [merged] = fixture()
  const [a, b] = merged.body.rows.slice(1)
  const first = a.cols[0]
  assert.equal(first.type, 'table_cell')
  a.cols.splice(0, 2, { ...first, rowspan: 2, colspan: 2 }, { type: 'dummy', count: 1 })
  b.cols.splice(0, 2, { type: 'dummy', count: 2 })
  const own = pickerTable(merged, { tableKey: merged.header.metadata.key, slot: { row: 1, col: 0, rowspan: 2, colspan: 2 } })
  assert.equal(own.rows, 3)
  const point = { ...corners, row: '1', endRow: '1' }
  for (const scope of ['row', 'column', 'range'] as const) {
    const draft = aggregateExpression(own, 'sum', scope, point, 'index')
    assert.match(draft.message!, /編集中/)
    assert.equal(draft.expression, undefined)
    assert.ok(intersects(draft.area!, own.target!))
  }
  assert.equal(aggregateExpression(own, 'sum', 'row', corners, 'index').expression, 'sum(row(self, 2))')
  for (const scope of ['above', 'left'] as const) {
    assert.equal(aggregateExpression(own, 'sum', scope, point, 'index').expression, undefined)
  }
})

test('dynamic ranges stop before the target along the selected axis and retain index functions', () => {
  const own = pickerTable(people, { tableKey: people.header.metadata.key, slot: { row: 3, col: 1, rowspan: 1, colspan: 1 } })
  assert.deepEqual(aggregateExpression(own, 'sum', 'above', corners, 'index'), {
    area: { top: 0, left: 1, bottom: 1, right: 1 },
    expression: 'sum(range(self, 0, column_index(), row_index() - 1, column_index()))',
  })
  assert.deepEqual(aggregateExpression(own, 'counta', 'left', corners, 'index'), {
    area: { top: 2, left: 0, bottom: 2, right: 0 },
    expression: 'counta(range(self, row_index(), 0, row_index(), column_index() - 1))',
  })
})
