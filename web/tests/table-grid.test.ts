import assert from 'node:assert/strict'
import { test } from 'node:test'
import { headerAt, layoutTable } from '../src/reader/tableGrid.ts'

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
