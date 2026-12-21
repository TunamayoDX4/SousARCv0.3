import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { TableCellHandle, TableNode, TableRow, TableSettings } from '../src/reader/types.ts'
import { cellTarget, rectTarget, rowTarget, selectCell, selectGrid, validGridTarget } from '../src/references/gridTarget.ts'

function key(n: number) {
  const bytes = Buffer.alloc(8)
  bytes.writeUInt32BE(n, 4)
  return bytes.toString('base64url')
}

const plain = (n: number, rowspan = 1, colspan = 1) =>
  ({ type: 'table_cell' as const, key: key(n), rowspan, colspan, children: [] })
const dummy = (count: number) => ({ type: 'dummy' as const, count })
const row = (n: number, ...cols: TableCellHandle<true>[]): TableRow<true> =>
  ({ type: 'table_row', key: key(n), cols })
const table = (rows: TableRow<true>[], settings: TableSettings = {}): TableNode<true> =>
  ({ type: 'table', header: { metadata: { key: key(0), id: 'test' }, settings }, body: { rows } })
const formula = { type: 'function_cell' as const, key: key(8), rowspan: 2, colspan: 2,
  formula: { language_version: 1 as const, source: '1 + 2' } }
const merged = table([
  row(1, plain(4), plain(5), plain(6)),
  row(2, plain(7, 2), formula, dummy(1)),
  row(3, dummy(3)),
], { header_position: 'first_row' })
const area = (top: number, left: number, bottom = top, right = left) => ({ top, left, bottom, right })

test('proposal expands to a whole owner, preserves formulas and trims compressed runs', () => {
  const request = area(2, 2)
  const result = rectTarget(merged, request)!
  assert.deepEqual(request, area(2, 2))
  assert.deepEqual(result, {
    area: area(1, 1, 2, 2), expanded: true,
    target: { kind: 'rect', table: key(0), width: 2, height: 2,
      owners: [{ key: key(8), row: 0, col: 0, rowspan: 2, colspan: 2 }] },
  })
  assert.deepEqual(rectTarget(merged, result.area), { ...result, expanded: false })
  assert.deepEqual(selectGrid(merged, result.target), table([row(2, formula, dummy(1)), row(3, dummy(2))]))
  assert.deepEqual(selectGrid(merged, rectTarget(merged, area(0, 1))!.target),
    table([row(1, plain(5))], { header_position: 'first_row' }))
  assert.deepEqual(rowTarget(merged, 2), {
    area: area(1, 0, 2, 2), expanded: true,
    target: { kind: 'row', table: key(0), keys: [key(2), key(3)] },
  })
  for (const n of [2, 3]) assert.equal(selectGrid(merged, { kind: 'row', table: key(0), keys: [key(n)] }), null)
  assert.deepEqual(selectGrid(merged, rowTarget(merged, 0, 2)!.target), merged)
})

test('the proposed area closes over chained merges on both axes', () => {
  const source = table([
    row(1, plain(5, 2), plain(6), plain(7, 1, 2), dummy(1)),
    row(2, dummy(1), plain(8, 1, 2), dummy(1), plain(9, 2)),
    row(3, plain(10), plain(11), plain(12), dummy(1)),
  ])
  const result = rectTarget(source, area(1, 0, 1, 1))!
  assert.equal(result.expanded, true)
  assert.deepEqual(result.area, area(0, 0, 2, 3))
  assert.deepEqual(selectGrid(source, result.target), source)
  assert.deepEqual(rowTarget(source, 2)?.area, result.area)
  assert.deepEqual(rowTarget(source, 0)?.area, result.area)
})

test('cell follows a surviving top-left key on split and stops when the owner disappears', () => {
  const split = table([row(2, plain(8), plain(9)), row(3, plain(10), plain(11))])
  const owner = cellTarget(merged, 2, 2)!
  assert.deepEqual(owner, cellTarget(merged, 1, 1))
  assert.deepEqual(selectCell(merged, owner), formula)
  assert.deepEqual(selectCell(split, owner), plain(8))
  assert.equal(selectCell(merged, cellTarget(split, 0, 1)!), null)
  assert.equal(selectCell(merged, { ...owner, table: key(999) }), null)
  assert.equal(selectGrid(split, rectTarget(merged, area(2, 2))!.target), null)
  assert.equal(selectGrid(merged, rectTarget(split, area(0, 0))!.target), null)
})

test('row and rect follow exterior movement, only rows admit inserted columns', () => {
  const settings = { header_position: 'first_column' } as const
  const first = row(1, plain(4), plain(5)), last = row(2, plain(6), plain(7))
  const source = table([first, last], settings)
  const rect = rectTarget(source, area(0, 0, 1, 1))!.target
  const both = rowTarget(source, 0, 1)!.target
  assert.deepEqual(selectGrid(source, rect), source)
  assert.equal(selectGrid(source, { ...rect, table: key(999) }), null)
  const moved = table([
    row(3, plain(8), plain(9), plain(10)),
    row(1, plain(11), plain(4), plain(5)),
    row(2, plain(12), plain(6), plain(7)),
  ], settings)
  assert.deepEqual(selectGrid(moved, rect), table([first, last]))
  assert.deepEqual(selectCell(moved, cellTarget(source, 1, 1)!), plain(7))
  const wider = table([
    row(1, plain(4), plain(11), plain(5)),
    row(2, plain(6), plain(12), plain(7)),
  ], settings)
  assert.deepEqual(selectGrid(wider, both), wider)
  assert.equal(selectGrid(wider, rect), null)
  const taller = table([first, row(3, plain(8), plain(9)), last], settings)
  assert.equal(selectGrid(taller, both), null)
  assert.equal(selectGrid(taller, rect), null)
  assert.equal(selectGrid(table([last, first]), both), null)
  assert.equal(selectGrid(table([last, first]), rect), null)
})

test('rejects malformed, ambiguous, out-of-bounds and noncanonical selections', () => {
  for (const bounds of [area(-1, 0), area(0, 0, 3, 2), area(0, 1, 0, 0), area(0.5, 0), area(1, NaN)]) {
    assert.equal(rectTarget(merged, bounds), null)
  }
  assert.equal(cellTarget(merged, 0, 3), null)
  assert.equal(rowTarget(merged, 1, 0), null)
  assert.equal(rowTarget(table([row(1)]), 0), null)
  assert.equal(rowTarget(table([row(1, plain(2), plain(2))]), 0), null)
  assert.equal(rowTarget(table([row(1, plain(2, 2))]), 0), null)
  const target = rectTarget(merged, area(0, 0, 0, 1))!.target
  const [a, b] = target.owners
  const one = { ...target, width: 1, owners: [a] }
  assert.ok(validGridTarget(one))
  for (const invalid of [
    null, {}, { ...one, extra: true }, { ...one, table: 'bad' }, { ...one, width: 1.5 },
    { ...one, owners: [null] }, { ...one, owners: [{ ...a, key: 'AAAAAAAAAAB' }] },
    { ...one, owners: [{ ...a, key: key(0) }] }, { ...one, owners: [{ ...a, col: -1 }] },
    { ...one, owners: [{ ...a, rowspan: 0 }] }, { ...one, owners: [{ ...a, col: 2 ** 32 }] },
    { ...target, owners: [a] }, { ...target, owners: [b, a] },
    { ...target, owners: [a, { ...b, key: a.key }] }, { ...target, owners: [{ ...a, colspan: 2 }, b] },
    { ...one, width: 1001, owners: [{ ...a, colspan: 1001 }] },
    { ...one, height: 65535, owners: [{ ...a, rowspan: 65535 }] },
    { kind: 'row', table: key(0), keys: [key(1), key(1)] },
    { kind: 'row', table: key(0), keys: [] }, { kind: 'cell', table: key(0), key: key(0) },
  ]) assert.equal(validGridTarget(invalid), false, JSON.stringify(invalid))
})

test('65,536 slots are allowed, including after expansion, with the same cap on whole rows', () => {
  const source = table([
    row(1, plain(2, 256, 256), dummy(255)),
    ...Array.from({ length: 255 }, (_, i) => row(i + 3, dummy(256))),
    row(258, plain(259, 1, 256), dummy(255)),
  ])
  const rect = rectTarget(source, area(255, 255))!
  assert.deepEqual(rect.area, area(0, 0, 255, 255))
  assert.ok(validGridTarget(rect.target))
  assert.ok(selectGrid(source, rect.target))
  assert.equal(validGridTarget({ ...rect.target, width: 257 }), false)
  assert.equal(rectTarget(source, area(255, 255, 256, 255)), null)
  assert.ok(rowTarget(source, 0, 255))
  assert.equal(rowTarget(source, 0, 256), null)
})
