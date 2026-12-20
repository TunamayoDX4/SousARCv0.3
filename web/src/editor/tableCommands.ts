import type { Node as PMNode } from 'prosemirror-model'
import { closeHistory } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import { isTableHeader, validTableSpan } from '../reader/tableGrid.ts'
import type { HeaderPosition } from '../reader/types.ts'
import { newKey, schema } from './schema.ts'
import type { TableAxisTarget } from './tableAxisActions.ts'
import { showTableFeedback, tableFeedback } from './tableFeedback.ts'
import { blankRow, cellAtPosition, cellBoundary, makeTable, selectedTable, tableIndex, type CellSlot, type SelectedTable } from './tableModel.ts'
import { blankCell, cellHasContent, cellStartSelection } from './tableCellContent.ts'
import { selectedCellArea } from './tableSelection.ts'

const n = schema.nodes
type Dispatch = ((tr: Transaction) => void) | undefined
export const maxNewCells = 65536
export const expansionMessage = 'この操作で一度に作成できるセル数を超えます。'
const limitMessage = '結合後のセルが表で扱える大きさを超えます。'
const limitHint = '結合範囲を小さくするか、先にセルの結合を解除してください。'

function blankSlot(row: number, col: number): CellSlot {
  return { row, col, rowspan: 1, colspan: 1, cell: blankCell(newKey()) }
}

function splitCost(slots: readonly CellSlot[]) {
  return slots.reduce((count, slot) => count + slot.rowspan * slot.colspan - 1, 0)
}

function splitOwner(slot: CellSlot) {
  const slots: CellSlot[] = []
  for (let row = slot.row; row < slot.row + slot.rowspan; row++) {
    for (let col = slot.col; col < slot.col + slot.colspan; col++) {
      slots.push(row === slot.row && col === slot.col ? { ...slot, rowspan: 1, colspan: 1 } : blankSlot(row, col))
    }
  }
  return slots
}

// Keep the owner's content and key even when a removed row/column contained its old origin.
export function buildRows(rows: readonly PMNode[], slots: readonly CellSlot[]) {
  const byRow: CellSlot[][] = rows.map(() => [])
  for (const slot of slots) byRow[slot.row].push(slot)
  return rows.map((row, i) => n.table_row.create(row.attrs, byRow[i].sort((a, b) => a.col - b.col).map(slot => {
    const { cell, rowspan, colspan } = slot
    return cell.attrs.rowspan === rowspan && cell.attrs.colspan === colspan ? cell :
      cell.type.create({ ...cell.attrs, rowspan, colspan }, cell.content)
  })))
}

export function replaceTable(state: EditorState, dispatch: NonNullable<Dispatch>, table: SelectedTable, updated: PMNode,
                      row = table.row, col = table.col, selectCaption = false) {
  const tr = closeHistory(state.tr).replaceWith(table.pos, table.pos + table.node.nodeSize, updated)
  const index = tableIndex(updated)
  const slot = index.grid.at(Math.min(row, index.grid.height - 1), Math.min(col, index.grid.width - 1))
  tr.setSelection(selectCaption && index.caption ? TextSelection.create(tr.doc, table.pos + 2) :
    slot ? cellStartSelection(tr.doc, table.pos + index.offsets.get(slot)!) : NodeSelection.create(tr.doc, table.pos))
  dispatch(tr.setMeta('ssdfTableEdit', true).scrollIntoView())
}

function warning(state: EditorState, dispatch: Dispatch, table: SelectedTable, cells: CellSlot[], message: string, hint?: string) {
  if (dispatch) dispatch(showTableFeedback(state.tr, table, { kind: 'warning', message, hint }, cells))
  return true
}

export function promotedFunctions(table: SelectedTable, axis: Axis) {
  if (table[axis] !== 0 || table.headerPosition !== (axis === 'row' ? 'first_row' : 'first_column')) return []
  return table.owners.filter(slot => slot[axis] === 1 && slot.cell.type === n.function_cell)
}

export const formulaHeaderMessage = '関数セルはヘッダにできません。先に通常セルに戻してください。'

export function setTableHeader(position: HeaderPosition): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    if (!table) return false
    if (!dispatch || table.headerPosition === position) return true
    const functions = table.owners.filter(s => s.cell.type === n.function_cell && isTableHeader(position, s.row, s.col))
    if (functions.length) return warning(state, dispatch, table, functions, formulaHeaderMessage)
    const blocked = table.owners.filter(slot => cellBoundary(position, slot) && slot.cell.type === n.table_header)
    if (blocked.length) return warning(state, dispatch, table, blocked, '結合されたヘッダセルが新しいヘッダの境界をまたいでいます。',
      '赤く表示されたセルの結合を解除してから、ヘッダの位置を変更してください。')
    const crossing = table.owners.filter(slot => cellBoundary(position, slot))
    if (splitCost(crossing) > maxNewCells) return warning(state, dispatch, table, crossing, expansionMessage, limitHint)
    const slots = table.owners.flatMap(slot => cellBoundary(position, slot) ? splitOwner(slot) : slot)
    const updated = makeTable(table.node.attrs.anchor, position, table.caption, buildRows(table.rows, slots), table.node.attrs)
    replaceTable(state, dispatch, table, updated, table.row, table.col, state.selection.$head.parent === table.caption)
    return true
  }
}

function merge(confirmed: boolean): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    const area = selectedCellArea(state.selection)
    if (!table?.slot || area?.pos !== table.pos) return false
    if (confirmed && tableFeedback(state)?.kind !== 'confirm') return false
    const { top, left, bottom, right, cells, partial } = area.rect
    if (partial.length) return warning(state, dispatch, table, partial, '選択範囲に、すでに結合されたセルの一部が含まれています。',
      '結合済みセル全体を選択してください。')
    if (cells.some(s => (s.cell.type === n.table_header) !== (cells[0].cell.type === n.table_header)))
      return warning(state, dispatch, table, cells, 'ヘッダセルと本文セルは結合できません。')
    if (!validTableSpan(bottom - top, right - left)) return warning(state, dispatch, table, cells, limitMessage, limitHint)
    if (!dispatch) return true
    const representative = table.grid.at(top, left)!
    const lost = cells.filter(slot => slot !== representative && cellHasContent(slot.cell))
    if (lost.length && !confirmed) {
      const count = lost.filter(slot => slot.cell.type === n.function_cell).length
      const message = '結合すると左上以外のセルの内容が失われます。' + (count ? `関数セル${count}件の式を含みます。` : '')
      dispatch(showTableFeedback(state.tr, table, { kind: 'confirm', message,
        hint: '左上のセルの内容を残して結合しますか？' }, lost))
      return true
    }
    const selected = new Set(cells)
    const slots = table.owners.filter(slot => !selected.has(slot))
    slots.push({ ...representative, rowspan: bottom - top, colspan: right - left })
    replaceTable(state, tr => dispatch(tr.setMeta('ssdfFunctionReplace', confirmed)), table, makeTable(table.node.attrs.anchor, table.headerPosition, table.caption,
      buildRows(table.rows, slots), table.node.attrs), top, left)
    return true
  }
}

export const mergeTableCells = merge(false)
export const confirmTableMerge = merge(true)

export const splitTableCell: Command = (state, dispatch) => {
  const table = selectedTable(state)
  if (!table?.slot || table.slot !== cellAtPosition(state.selection.$anchor)?.slot ||
      (table.slot.rowspan === 1 && table.slot.colspan === 1)) return false
  if (dispatch) {
    const slots = table.owners.flatMap(slot => slot === table.slot ? splitOwner(slot) : slot)
    replaceTable(state, dispatch, table, makeTable(table.node.attrs.anchor, table.headerPosition, table.caption, buildRows(table.rows, slots), table.node.attrs))
  }
  return true
}

type TableAction = 'row-add' | 'row-remove' | 'col-add' | 'col-remove' | 'caption' | 'caption-remove'
type Axis = 'row' | 'col'

function insertionBounds(state: EditorState, table: SelectedTable) {
  const { slot, row: top, col: left } = table
  const area = selectedCellArea(state.selection)
  // The menu target can be any owner in the rectangle, or an unrelated cell.
  if (slot && area?.pos === table.pos && area.rect.cells.includes(slot)) return area.rect
  // A caption or a table selection uses the first line on each nonempty axis.
  if (!slot) return { top, left, bottom: Math.min(1, table.grid.height), right: Math.min(1, table.grid.width) }
  return { top, left, bottom: top + slot.rowspan, right: left + slot.colspan }
}

export function tableInsertion(state: EditorState, table: SelectedTable, axis: Axis, placement: TableAxisTarget['placement']) {
  const { top, left, bottom, right } = insertionBounds(state, table)
  const cursor = { row: top, col: left }
  if (placement === 'after') cursor[axis] = axis === 'row' ? bottom : right
  const line = cursor[axis]
  const span = axis === 'row' ? 'rowspan' : 'colspan'
  const crossing = table.owners.filter(s => s[axis] < line && line < s[axis] + s[span])
  if (crossing.length) {
    const operation = placement === 'after' ? '追加' : '挿入'
    return { crossing, message: `${operation}位置をまたぐ結合セルがあります。先に結合を解除してください。` }
  }
  return { cursor }
}

// Both callers validate the boundary and the allocation limit before building cells.
export function insertLine(table: SelectedTable, axis: Axis, line: number, breadth: number, incoming?: ReturnType<typeof tableIndex>) {
  const row = axis === 'row'
  const across = row ? 'width' : 'height'
  const oldBreadth = table.grid[across]
  const length = row ? table.grid.height : table.grid.width
  const slots = table.owners.map(s => s[axis] >= line ? { ...s, [axis]: s[axis] + 1 } : s)
  for (const s of incoming?.owners ?? []) slots.push({ ...s, [axis]: line })
  function pad(index: number, start: number) {
    for (let i = start; i < breadth; i++) slots.push(row ? blankSlot(index, i) : blankSlot(i, index))
  }
  pad(line, incoming?.grid[across] ?? 0)
  if (breadth > oldBreadth) {
    for (let i = 0; i < length; i++) pad(i < line ? i : i + 1, oldBreadth)
  }
  const rows = [...table.rows]
  if (row) rows.splice(line, 0, incoming?.rows[0] ?? blankRow(0))
  else while (rows.length < breadth) rows.push(blankRow(0))
  return makeTable(table.node.attrs.anchor, table.headerPosition, table.caption, buildRows(rows, slots), table.node.attrs)
}

function removeLine(table: SelectedTable, axis: Axis) {
  const span = axis === 'row' ? 'rowspan' : 'colspan'
  const line = table[axis]
  const slots: CellSlot[] = []
  for (const slot of table.owners) {
    if (slot[axis] > line) slots.push({ ...slot, [axis]: slot[axis] - 1 })
    else if (slot[axis] + slot[span] <= line) slots.push(slot)
    else if (slot[span] > 1) slots.push({ ...slot, [span]: slot[span] - 1 })
  }
  return slots
}

export function tableCommand(action: TableAction): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    if (!table) return false
    if (action === 'caption' || action === 'caption-remove') {
      if (action === 'caption-remove' && !table.caption) return false
      if (dispatch) {
        if (action === 'caption' && table.caption) {
          dispatch(state.tr.setSelection(TextSelection.create(state.doc, table.pos + 2)).scrollIntoView())
        } else {
          const caption = action === 'caption' ? n.caption.create() : null
          replaceTable(state, dispatch, table, makeTable(table.node.attrs.anchor, table.headerPosition, caption, table.rows, table.node.attrs),
            table.row, table.col, !!caption)
        }
      }
      return true
    }
    const axis = action.startsWith('row') ? 'row' : 'col'
    const size = axis === 'row' ? table.grid.height : table.grid.width
    const insert = action.endsWith('add')
    if (!insert && !size) return false
    if (!dispatch) return true
    if (insert) {
      const { cursor, crossing, message } = tableInsertion(state, table, axis, 'after')
      if (crossing) return warning(state, dispatch, table, crossing, message)
      const { width, height } = table.grid
      const breadth = axis === 'row' ? (height ? width : 1) : Math.max(1, height)
      if (breadth > maxNewCells) return warning(state, dispatch, table, table.slot ? [table.slot] : [], expansionMessage, limitHint)
      replaceTable(state, dispatch, table, insertLine(table, axis, cursor[axis], breadth), cursor.row, cursor.col)
      return true
    }
    const functions = promotedFunctions(table, axis)
    if (functions.length) return warning(state, dispatch, table, functions, formulaHeaderMessage)
    const slots = removeLine(table, axis)
    const rows = [...table.rows]
    if (axis === 'row') rows.splice(table.row, 1)
    // Removing the old header can promote a merged body cell across the new boundary.
    const crossing = slots.filter(slot => cellBoundary(table.headerPosition, slot))
    if (splitCost(crossing) > maxNewCells) return warning(state, dispatch, table, table.slot ? [table.slot] : [], expansionMessage, limitHint)
    const scoped = slots.flatMap(slot => cellBoundary(table.headerPosition, slot) ? splitOwner(slot) : slot)
    const updated = makeTable(table.node.attrs.anchor, table.headerPosition, table.caption, buildRows(rows, scoped), table.node.attrs)
    replaceTable(state, dispatch, table, updated)
    return true
  }
}

// Owner order is already the logical top-left order, including across fully covered rows.
export function nextCell(direction: -1 | 1): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    if (!table?.slot) return false
    const next = table.owners[table.owners.indexOf(table.slot) + direction]
    if (!next) return false
    dispatch?.(state.tr.setSelection(cellStartSelection(state.doc, table.pos + table.offsets.get(next)!)).scrollIntoView())
    return true
  }
}
