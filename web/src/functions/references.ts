import { isTableHeader, type TableLayout, type TableSlot } from '../reader/tableGrid.ts'
import type { InlineNode, RealTableCell, TableHeader } from '../reader/types.ts'
import { inlineLabel } from './values.ts'

export type Access = 'inner' | 'text' | 'number'
export type Address = 'index' | 'name' | 'offset'
export type SourceGrid = TableLayout<RealTableCell<true>>
export type SourceSlot = TableSlot<RealTableCell<true>>
export type Inputs = ReadonlyMap<string, InlineNode<true>[]>

// A placeholder can be shown in the picker but must never become an authored name.
export function cellLabel(nodes: InlineNode<true>[], inputs?: Inputs) {
  if (!nodes.some(node => node.type === 'inline_reference')) return inlineLabel(nodes)
  const resolved: InlineNode<true>[] = []
  for (const node of nodes) {
    if (node.type === 'inline_reference') {
      const value = inputs?.get(node.key)
      if (!value) return
      for (const child of value) resolved.push(child)
    } else resolved.push(node)
  }
  return inlineLabel(resolved)
}

export function stringLiteral(value: string) {
  return /[\p{Cc}]/u.test(value.replaceAll('\n', '')) ? null : JSON.stringify(value)
}

export function headerLiteral(grid: SourceGrid, position: 'first_row' | 'first_column', index: number, inputs?: Inputs) {
  const owner = position === 'first_row' ? grid.at(0, index) : grid.at(index, 0)
  // A merged header names more than one coordinate, even if its label
  // occurs only once. Match the evaluator's exact, per-axis comparison.
  if (!owner || owner.rowspan > 1 || owner.colspan > 1 || owner.cell.type !== 'table_cell') return null
  const name = cellLabel(owner.cell.children, inputs)
  if (!name) return null
  const ambiguous = (other: SourceSlot) => {
    if (other === owner || other.cell.type !== 'table_cell') return false
    const label = cellLabel(other.cell.children, inputs)
    return label === undefined || label === name
  }
  if (position === 'first_row' ? grid.byRow[0].some(ambiguous) :
    grid.byRow.some(([first]) => first?.col === 0 && ambiguous(first))) return null
  return stringLiteral(name)
}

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
export function referenceExpression(header: TableHeader, grid: SourceGrid, slot: SourceSlot,
  current: { tableKey: string; slot: { row: number; col: number } }, address: Address, access: Access, inputs?: Inputs) {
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
    const literal = headerLiteral(grid, position, position === 'first_row' ? col : row, inputs)
    if (!literal) return null
    return `cell_ref(${table}, ${position === 'first_column' ? literal : row}, ${position === 'first_row' ? literal : col})` + method
  }
  return `cell_ref(${table}, ${row}, ${col})` + method
}
