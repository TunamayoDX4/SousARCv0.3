import { layoutTableRows } from '../reader/tableGrid.ts'
import type { TableNode } from '../reader/types.ts'
import { cellLabel, dataPoint, headerLiteral, stringLiteral, tableExpression, type Access, type Address, type Inputs } from './references.ts'

type Point = { row: number; col: number }
type Span = { rowspan: number; colspan: number }
export type Axis = 'row' | 'column'
export type By = Exclude<Address, 'offset'>
export type Aggregate = 'sum' | 'average' | 'min' | 'max' | 'count' | 'counta'
export type Scope = Axis | 'range' | 'above' | 'left'
export type Area = { top: number; left: number; bottom: number; right: number }
export type Draft = { expression?: string; message?: string; area?: Area }

export function pickerTable({ header, body }: TableNode<true>, current: { tableKey: string; slot: Point & Span }) {
  const grid = layoutTableRows(body.rows, header.settings.header_position)
  const ref = tableExpression(header.metadata.key, current.tableKey)
  const { row: rows, col: cols } = dataPoint(header, { row: grid.height, col: grid.width })
  const target = ref === 'self' ? { ...dataPoint(header, current.slot),
    rowspan: current.slot.rowspan, colspan: current.slot.colspan } : undefined
  return { header, grid, ref, rows, cols, target }
}
export type PickerTable = ReturnType<typeof pickerTable> & { inputs?: Inputs }

export function hasNames(table: PickerTable, axis: Axis) {
  return table.header.settings.header_position === (axis === 'row' ? 'first_column' : 'first_row')
}

function position(table: PickerTable, axis: Axis, index: number, by: By) {
  if (by === 'index') return String(index)
  if (!hasNames(table, axis)) return null
  return headerLiteral(table.grid, axis === 'row' ? 'first_column' : 'first_row', index, table.inputs)
}

const invalidName = '見出し名を確認できません。空欄・重複・結合した見出しは番号で指定してください。'
const outOfBounds = '見出しを除き、表の範囲内の番号を0から指定してください。'

export function coordinate(value: string, limit: number) {
  return /^\d+$/.test(value) && Number(value) < limit ? Number(value) : undefined
}

export type Argument = { kind: 'text' | 'expression' | 'empty'; value: string }
export type Lookup = {
  direction: Axis
  search: string
  result: string
  searchBy: By | 'row_name'
  resultBy: Address | 'row_name'
  term: Argument
  match: 'exact' | 'prefix' | 'regex'
  duplicates: 'first' | 'unique'
  access: Access
  fallback?: Argument
}

function argument({ kind, value }: Argument) {
  if (kind === 'empty') return '""'
  if (kind === 'expression') return value.trim()
  return value && stringLiteral(value)
}

// Only the first data column supplies row names. A horizontal merge still
// identifies one row. Never use a formula's source or a placeholder as a name.
function rowName(table: PickerTable, index: number) {
  if (table.header.settings.header_position !== 'first_row') return
  const owner = table.grid.at(index + 1, 0)
  if (!owner || owner.rowspan > 1 || owner.cell.type !== 'table_cell') return
  const name = cellLabel(owner.cell.children, table.inputs)
  if (!name) return
  for (const [first] of table.grid.byRow) {
    if (first?.col !== 0 || first.row === 0 || first === owner || first.cell.type !== 'table_cell') continue
    const other = cellLabel(first.cell.children, table.inputs)
    if (other === undefined || other === name) return
  }
  const literal = stringLiteral(name)
  return literal && `row_name(${literal})`
}

export function lookupExpression(table: PickerTable, options: Lookup): Draft {
  const { direction, search, result, searchBy, resultBy, term, match, duplicates, access, fallback } = options
  const axis = direction === 'row' ? 'column' : 'row'
  const limit = axis === 'column' ? table.cols : table.rows
  const from = coordinate(search, limit)
  const to = coordinate(result, limit)
  if (!search || !result) return {}
  if (from === undefined || to === undefined) return { message: outOfBounds }
  if ((searchBy === 'row_name' || resultBy === 'row_name') && table.target?.col === 0) {
    return { message: '行名の確認に編集中のセルを含むため、行番号で指定してください。' }
  }
  function selector(index: number, by: Lookup['searchBy']) {
    if (by === 'row_name') return axis === 'row' && rowName(table, index)
    return position(table, axis, index, by)
  }
  const key = selector(from, searchBy)
  const value = resultBy === 'offset' ? `offset(${to - from})` : selector(to, resultBy)
  if (!key || !value) {
    const by = !key ? searchBy : resultBy
    return { message: by === 'row_name' ? '先頭列で行名を確認できません。空欄・重複・縦結合・関数セルは番号で指定してください。' : invalidName }
  }
  const needle = argument(term)
  if (!needle) return { message: '検索語を入力するか、空文字を選んでください。' }
  const args = [table.ref, key, needle, value]
  if (match !== 'exact' || duplicates === 'unique') args.push(`"${match}"`)
  if (duplicates === 'unique') args.push('"unique"')
  const lookup = `lookup_${direction}(${args.join(', ')}).${access}()`
  if (!fallback) return { expression: lookup }
  const alternative = argument(fallback)
  if (!alternative || (access !== 'text' && fallback.kind !== 'expression')) {
    return { message: '取り出し方と同じ型の代替値を入力してください。' }
  }
  return { expression: `if_missing(${lookup}, ${alternative})` }
}

// Coordinates are relative to the data area. Never expand a merged cell into its covered slots.
export function intersects(area: Area, slot: Point & Span) {
  return slot.row <= area.bottom && slot.row + slot.rowspan > area.top &&
    slot.col <= area.right && slot.col + slot.colspan > area.left
}

export type Corners = { row: string; col: string; endRow: string; endCol: string }

export function aggregateExpression(table: PickerTable, operation: Aggregate, scope: Scope,
  corners: Corners, by: By): Draft {
  const { rows, cols, ref, target } = table
  if (rows < 1 || cols < 1) return { message: '集計できるデータセルがありません。' }
  let area: Area
  let range: string
  if (scope === 'above' || scope === 'left') {
    if (!target || !(scope === 'above' ? target.row : target.col)) {
      return { message: 'このセルの前にデータセルがありません。' }
    }
    const { row, col } = target
    area = scope === 'above' ? { top: 0, left: col, bottom: row - 1, right: col } :
      { top: row, left: 0, bottom: row, right: col - 1 }
    range = scope === 'above' ? 'range(self, 0, column_index(), row_index() - 1, column_index())' :
      'range(self, row_index(), 0, row_index(), column_index() - 1)'
  } else if (scope === 'range') {
    const row = coordinate(corners.row, rows), col = coordinate(corners.col, cols)
    const endRow = coordinate(corners.endRow, rows), endCol = coordinate(corners.endCol, cols)
    if (row === undefined || col === undefined || endRow === undefined || endCol === undefined) {
      if (Object.values(corners).includes('')) return {}
      return { message: outOfBounds }
    }
    area = { top: Math.min(row, endRow), left: Math.min(col, endCol),
      bottom: Math.max(row, endRow), right: Math.max(col, endCol) }
    range = `range(${ref}, ${area.top}, ${area.left}, ${area.bottom}, ${area.right})`
  } else {
    const field = scope === 'row' ? corners.row : corners.col
    if (!field) return {}
    const index = coordinate(field, scope === 'row' ? rows : cols)
    if (index === undefined) return { message: outOfBounds }
    area = scope === 'row' ? { top: index, left: 0, bottom: index, right: cols - 1 } :
      { top: 0, left: index, bottom: rows - 1, right: index }
    const arg = position(table, scope, index, by)
    if (!arg) return { area, message: invalidName }
    range = `${scope}(${ref}, ${arg})`
  }
  if (target && intersects(area, target)) return { area, message: '編集中のセルを含む範囲は集計できません。' }
  return { area, expression: `${operation}(${range})` }
}
