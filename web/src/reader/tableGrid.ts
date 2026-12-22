import type { HeaderPosition, InlineNode, RealTableCell, TableCellHandle, TableRow } from './types.ts'

export interface TableSlot<T> {
  cell: T
  row: number
  col: number
  rowspan: number
  colspan: number
}

export interface TableLayout<T> {
  width: number
  height: number
  /** Cells whose top-left corner lies on each row, in column order. */
  byRow: TableSlot<T>[][]
  at(row: number, col: number): TableSlot<T> | undefined
}

/** Native HTML span limits; cap the number of editable cells created by one split. */
export function validTableSpan(rowspan: number, colspan: number) {
  return Number.isInteger(rowspan) && rowspan >= 1 && rowspan <= 65534 &&
    Number.isInteger(colspan) && colspan >= 1 && colspan <= 1000 && rowspan * colspan <= 65536
}

function inBounds(height: number, width: number, row: number, col: number) {
  return Number.isInteger(row) && row >= 0 && row < height && Number.isInteger(col) && col >= 0 && col < width
}

export function layoutTable<T>(
  rows: readonly (readonly T[])[],
  span: (cell: T) => { rowspan?: number; colspan?: number },
): TableLayout<T> {
  const byRow: TableSlot<T>[][] = []
  const firstColumn: (TableSlot<T> | undefined)[] = []
  const width = rows[0]?.reduce((total, cell) => total + (span(cell).colspan ?? 1), 0) ?? 0
  if (!Number.isSafeInteger(width)) throw new RangeError('Invalid table width')
  // A column becomes available again at the bottom edge of its previous owner.
  // Even a row covered by thousands of continuing spans takes constant time.
  const openings: [number, number][][] = []
  if (width > 0) openings[0] = [[0, width]]
  for (const [row, cells] of rows.entries()) {
    const starting: TableSlot<T>[] = []
    const gaps = openings[row] ?? []
    gaps.sort((a, b) => a[0] - b[0])
    let index = 0
    let col = 0
    let end = 0
    for (const cell of cells) {
      const { rowspan = 1, colspan = 1 } = span(cell)
      if (!validTableSpan(rowspan, colspan) || rowspan > rows.length - row) {
        throw new RangeError('Invalid table cell extent')
      }
      if (col === end) {
        if (index === gaps.length) throw new RangeError('Table row exceeds its width')
        const gap = gaps[index++]
        col = gap[0]
        end = gap[1]
        while (index < gaps.length && gaps[index][0] === end) end = gaps[index++][1]
      }
      if (colspan > end - col) throw new RangeError('Overlapping table cells or invalid width')
      starting.push({ cell, row, col, rowspan, colspan })
      if (row + rowspan < rows.length) (openings[row + rowspan] ??= []).push([col, col + colspan])
      col += colspan
    }
    if (index !== gaps.length || col !== end) throw new RangeError('Nonrectangular table')
    byRow.push(starting)
    firstColumn.push(starting[0]?.col === 0 ? starting[0] : firstColumn[row - 1])
  }
  return {
    width, height: rows.length, byRow,
    at(row, col) {
      if (!inBounds(rows.length, width, row, col)) return
      if (col === 0) return firstColumn[row]
      // Only owner cells are stored. Large horizontal spans cost one slot.
      for (let origin = row; origin >= 0; origin--) {
        const cells = byRow[origin]
        let lo = 0
        let hi = cells.length
        while (lo < hi) {
          const mid = Math.floor((lo + hi) / 2)
          if (cells[mid].col <= col) lo = mid + 1
          else hi = mid
        }
        const slot = cells[lo - 1]
        if (slot && slot.col + slot.colspan > col && slot.row + slot.rowspan > row) return slot
      }
      return undefined
    },
  }
}

export function isTableHeader(position: HeaderPosition, row: number, col: number) {
  return (position === 'first_row' && row === 0) || (position === 'first_column' && col === 0)
}

/** An explicit coordinate keeps its axis. A cell-local lookup uses its slot's row and col. */
export function headerAt<T>(layout: TableLayout<T>, position: HeaderPosition, row: number, col: number) {
  if (position === 'none' || !inBounds(layout.height, layout.width, row, col)) return
  return layout.at(position === 'first_row' ? 0 : row, position === 'first_column' ? 0 : col)
}

/** Encode each uncovered interval between real cell origins as one dummy run. */
export function encodeTableRow<T, K extends boolean>(slots: readonly TableSlot<T>[], width: number,
  readCell: (slot: TableSlot<T>) => RealTableCell<K>): TableCellHandle<K>[] {
  const cols: TableCellHandle<K>[] = []
  let col = 0
  function gap(end: number) {
    const count = end - col
    if (count > 0xffffffff) throw new RangeError('Table dummy count exceeds u32')
    if (count > 0) cols.push({ type: 'dummy', count })
  }
  for (const slot of slots) {
    gap(slot.col)
    cols.push(readCell(slot))
    col = slot.col + 1
  }
  gap(width)
  return cols
}

const cellContent = new Set<InlineNode['type']>([
  'text', 'code', 'strong', 'emphasis', 'italic', 'small', 'strike',
  'ruby', 'text_color', 'background_color', 'link', 'inline_image', 'inline_reference',
])

/** Validate compressed rows and return an owner-only grid. */
export function layoutTableRows<K extends boolean>(rows: readonly TableRow<K>[], position: HeaderPosition = 'none') {
  if (!['none', 'first_row', 'first_column'].includes(position)) throw new RangeError('Invalid table header position')
  const cells = rows.map(row => {
    if (!row || row.type !== 'table_row' || !Array.isArray(row.cols)) throw new RangeError('Invalid table row')
    return row.cols.filter((handle): handle is RealTableCell<K> => {
      if (!handle) throw new RangeError('Invalid table cell handle')
      if (handle.type === 'dummy') {
        if (!Number.isInteger(handle.count) || handle.count < 1 || handle.count > 0xffffffff ||
            Object.keys(handle).some(key => key !== 'type' && key !== 'count')) {
          throw new RangeError('Invalid dummy run')
        }
        return false
      }
      if (handle.type === 'function_cell') {
        const language = handle.formula?.language_version
        if (!handle.key || (language !== 1 && language !== 2 && language !== 3 && language !== 4) || typeof handle.formula.source !== 'string' ||
          Object.keys(handle.formula).some(key => !['language_version', 'source'].includes(key)) ||
          Object.keys(handle).some(key => !['type', 'key', 'rowspan', 'colspan', 'formula'].includes(key))) {
          throw new RangeError('Invalid function cell')
        }
        return true
      }
      if (handle.type !== 'table_cell' || 'formula' in handle || !Array.isArray(handle.children) ||
          !handle.children.every(child => child && cellContent.has(child.type))) {
        throw new RangeError('Invalid table cell')
      }
      return true
    })
  })
  const grid = layoutTable(cells, cell => cell)
  for (const [r, slots] of grid.byRow.entries()) {
    for (const slot of slots) {
      if (slot.cell.type === 'function_cell' && isTableHeader(position, slot.row, slot.col)) {
        throw new RangeError('Function cell in header')
      }
      if ((position === 'first_row' && slot.row === 0 && slot.rowspan > 1) ||
          (position === 'first_column' && slot.col === 0 && slot.colspan > 1)) {
        throw new RangeError('Table cell crosses header boundary')
      }
    }
    const expected = encodeTableRow(slots, grid.width, slot => slot.cell)
    const actual = rows[r].cols
    if (expected.length !== actual.length || expected.some((handle, i) =>
      handle.type === 'dummy' ? actual[i].type !== 'dummy' || actual[i].count !== handle.count : actual[i] !== handle)) {
      throw new RangeError('Invalid table dummy layout')
    }
  }
  return grid
}
