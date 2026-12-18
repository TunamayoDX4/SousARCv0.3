import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { TableCell } from '../src/reader/types.ts'
import { encodeTableRow, headerAt, layoutTable, layoutTableRows } from '../src/reader/tableGrid.ts'

type Cell = { name: string; rowspan?: number; colspan?: number }
const layout = (rows: Cell[][]) => layoutTable(rows, cell => cell)

test('a merged cell uses its top-left header and explicit coordinates resolve their own header', () => {
  const grid = layout([
    [{ name: '名前' }, { name: '種類', colspan: 2 }],
    [{ name: '春', rowspan: 2, colspan: 2 }, { name: 'a' }],
    [{ name: 'b' }],
  ])
  const owner = grid.at(2, 1)!
  assert.equal(owner.cell.name, '春')
  assert.deepEqual([owner.row, owner.col], [1, 0])
  assert.equal(headerAt(grid, 'first_row', owner.row, owner.col)?.cell.name, '名前')
  assert.equal(headerAt(grid, 'first_row', 2, 1)?.cell.name, '種類')
  assert.equal(headerAt(grid, 'first_row', 2, 2)?.cell.name, '種類')
  assert.equal(headerAt(grid, 'first_column', 2, 2)?.cell.name, '春')
  assert.equal(headerAt(grid, 'none', 1, 1), undefined)
  assert.equal(headerAt(grid, 'first_row', 8, 1), undefined)
})

test('fully covered rows, empty tables, sparse large extents and malformed rectangles', () => {
  const cell = { name: 'a', colspan: 1000, rowspan: 2 }
  const grid = layout([[cell], []])
  assert.equal(grid.width, 1000)
  assert.equal(grid.byRow[1].length, 0)
  assert.equal(grid.at(1, 999)?.cell, cell)
  assert.equal(layout([]).width, 0)
  assert.equal(layout([[], []]).height, 2)
  const a = { name: 'a' }
  assert.throws(() => layout([[a], []]))
  assert.throws(() => layout([[cell]]))
  assert.throws(() => layout([[a, { ...a, rowspan: 2 }], [{ ...a, colspan: 2 }]]))
  assert.throws(() => layout([[{ ...a, colspan: 0 }]]))
})

test('extents fit native table rendering and can be expanded into editable cells', () => {
  assert.throws(() => layout([[{name: 'wide', colspan: 1001}]]))
  assert.throws(() => layout([[{name: 'tall', rowspan: 65535}]]))
  assert.throws(() => layout([[{name: 'area', rowspan: 100, colspan: 1000}], ...Array.from({length: 99}, () => [])]))
})

const real = (rowspan = 1, colspan = 1): TableCell => ({ type: 'table_cell' as const, rowspan, colspan, children: [] })
const dummy = (count: number) => ({ type: 'dummy' as const, count })
const row = (...cols: (ReturnType<typeof real> | ReturnType<typeof dummy>)[]) => ({ type: 'table_row' as const, cols })

test('v9 compresses contiguous occupied coordinates across different owners', () => {
  const a = real(2, 2), b = real(2, 3), c = real()
  const rows = [row(a, dummy(1), b, dummy(2), c), row(dummy(5), real())]
  const grid = layoutTableRows(rows)
  assert.equal(grid.width, 6)
  assert.equal(grid.at(1, 0)?.cell, a)
  assert.equal(grid.at(1, 4)?.cell, b)
  assert.deepEqual(grid.byRow.map(slots => encodeTableRow(slots, grid.width, slot => slot.cell)),
    rows.map(r => r.cols))
  assert.equal(layoutTableRows([row(), row()]).width, 0)
  assert.equal(layoutTableRows([]).height, 0)
})

test('v9 rejects noncanonical or inconsistent runs, invalid spans and header crossings', () => {
  const a = real(2, 2), b = real(2, 2)
  for (const rows of [
    [row(a, dummy(1), b, dummy(1)), row(dummy(2), dummy(2))],
    [row(a, b, dummy(2)), row(dummy(4))],
    [row(a, dummy(1), b, dummy(1)), row(dummy(3))],
    [row(a, dummy(1), b, dummy(1)), row(dummy(5))],
    [row(a, dummy(1), b, dummy(1)), row()],
    [row(a, dummy(1), b, dummy(1)), row(dummy(4), real())],
    [row(real(), dummy(1))],
    [row(dummy(0))], [row(dummy(0x100000000))], [row(dummy(1.5))],
    [row({ ...real(), children: [{ type: 'paragraph' as const, children: [] }] } as unknown as ReturnType<typeof real>)],
    [row(real(0))],
  ]) assert.throws(() => layoutTableRows(rows))
  const merged = [row(a, dummy(1)), row(dummy(2))]
  assert.throws(() => layoutTableRows(merged, 'first_row'))
  assert.throws(() => layoutTableRows(merged, 'first_column'))
})
