import { headerAt, isTableHeader, type TableLayout, type TableSlot } from '../reader/tableGrid.ts'
import type { RealTableCell, TableHeader } from '../reader/types.ts'
import { inlineLabel } from './values.ts'

export type Access = 'inner' | 'text' | 'number'
export type Address = 'index' | 'name' | 'offset'
export type SourceSlot = TableSlot<RealTableCell<true>>

export function tableExpression(key: string, current: string) {
  return key === current ? 'self' : `table("${key}")`
}

export function dataPoint(header: TableHeader, slot: { row: number; col: number }) {
  const position = header.settings.header_position
  return { row: slot.row - Number(position === 'first_row'), col: slot.col - Number(position === 'first_column') }
}

export function locationLabel({ row, col }: { row: number; col: number }) {
  if (row < 0) return `列見出し ${col + 1}`
  if (col < 0) return `行見出し ${row + 1}`
  return `データ${row + 1}行目・${col + 1}列目 (${row}, ${col})`
}

/** Build references only from the selected SSDF table and its real owner slots. */
export function referenceExpression(header: TableHeader, grid: TableLayout<RealTableCell<true>>, slot: SourceSlot,
  current: { tableKey: string; slot: { row: number; col: number } }, address: Address, access: Access) {
  const table = tableExpression(header.metadata.key, current.tableKey)
  const position = header.settings.header_position ?? 'none'
  const { row, col } = dataPoint(header, slot)
  const method = `.${access}()`
  if (isTableHeader(position, slot.row, slot.col)) {
    return (row < 0 ? `column_header(${table}, ${col})` : `row_header(${table}, ${row})`) + method
  }
  if (address === 'offset' && table === 'self') {
    return `cell_offset(${slot.row - current.slot.row}, ${slot.col - current.slot.col})` + method
  }
  if (address === 'name' && position !== 'none') {
    const owner = headerAt(grid, position, slot.row, slot.col)
    // A merged header names more than one coordinate, even if its label
    // occurs only once. Match the evaluator's exact, per-axis comparison.
    if (!owner || owner.rowspan > 1 || owner.colspan > 1 || owner.cell.type !== 'table_cell') return null
    const name = inlineLabel(owner.cell.children)
    if (!name || /[\p{Cc}]/u.test(name.replaceAll('\n', ''))) return null
    const duplicate = (other: SourceSlot) => other !== owner && other.cell.type === 'table_cell' &&
      inlineLabel(other.cell.children) === name
    if (position === 'first_row' ? grid.byRow[0].some(duplicate) :
      grid.byRow.some(([first]) => first?.col === 0 && duplicate(first))) return null
    const literal = JSON.stringify(name)
    return `cell_ref(${table}, ${position === 'first_column' ? literal : row}, ${position === 'first_row' ? literal : col})` + method
  }
  return `cell_ref(${table}, ${row}, ${col})` + method
}
