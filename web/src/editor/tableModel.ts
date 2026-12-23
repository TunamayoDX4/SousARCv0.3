import type { Node as PMNode, ResolvedPos } from 'prosemirror-model'
import { NodeSelection, type EditorState } from 'prosemirror-state'
import { isTableHeader, layoutTable, type TableSlot } from '../reader/tableGrid.ts'
import type { HeaderPosition } from '../reader/types.ts'
import { blankCell } from './tableCellContent.ts'
import { schema } from './schema.ts'

const n = schema.nodes
export type CellSlot = TableSlot<PMNode>

export function cellBoundary(position: HeaderPosition, slot: CellSlot) {
  return (position === 'first_row' && slot.row === 0 && slot.rowspan > 1) ||
    (position === 'first_column' && slot.col === 0 && slot.colspan > 1)
}

function rowLayout(rows: readonly PMNode[]) {
  return layoutTable(rows.map(row => row.children), cell => cell.attrs)
}

export function tableParts(table: PMNode) {
  const caption = table.firstChild?.type === n.caption ? table.firstChild : null
  const rows = table.children.filter(child => child !== caption).flatMap(group => group.children)
  return { caption, rows }
}

// Header node types, scopes, and row groups are projections of the logical grid.
export function makeTable(anchor: string | null, headerPosition: HeaderPosition, caption: PMNode | null, rows: readonly PMNode[], attrs: { tableId?: string | null; description?: string | null } = {}) {
  if (!['none', 'first_row', 'first_column'].includes(headerPosition)) throw new RangeError('Invalid table header position')
  const grid = rowLayout(rows)
  const scoped = rows.map((row, r) => {
    const cells = grid.byRow[r].map(slot => {
      if (cellBoundary(headerPosition, slot)) throw new RangeError('Table cell crosses header boundary')
      const { cell } = slot
      if (!isCell(cell) || !cell.type.validContent(cell.content)) throw new RangeError('Invalid table cell content')
      const header = isTableHeader(headerPosition, slot.row, slot.col)
      if (cell.type === n.function_cell) {
        if (header) throw new RangeError('Function cell in header')
        return cell
      }
      const type = header ? n.table_header : n.table_cell
      const scope = headerPosition === 'first_row' ? 'col' : 'row'
      return type === cell.type && (!header || scope === cell.attrs.scope) ? cell :
        type.create({ ...cell.attrs, scope }, cell.content)
    })
    return cells.every((cell, i) => cell === row.child(i)) ? row : n.table_row.create(row.attrs, cells)
  })
  const groups = headerPosition === 'first_row' && scoped.length
    ? [n.table_head.create(null, scoped[0]), n.table_body.create(null, scoped.slice(1))]
    : [n.table_body.create(null, scoped)]
  return n.table.create({ anchor, headerPosition, tableId: attrs.tableId ?? null, description: attrs.description ?? null }, caption ? [caption, ...groups] : groups)
}

export function blankRow(width: number) {
  return n.table_row.create(null, Array.from({ length: width }, () => blankCell()))
}

export function isCell(node: PMNode) {
  return node.type === n.table_cell || node.type === n.table_header || node.type === n.function_cell
}

function indexTable(node: PMNode) {
  const { caption, rows } = tableParts(node)
  const grid = rowLayout(rows)
  const owners = grid.byRow.flat()
  const byOffset = new Map<number, CellSlot>()
  const offsets = new Map<CellSlot, number>()
  let i = 0
  node.descendants((child, pos) => {
    if (isCell(child)) {
      const slot = owners[i++]
      byOffset.set(pos + 1, slot)
      offsets.set(slot, pos + 1)
      return false
    }
    return true
  })
  return { rows, caption, grid, owners, byOffset, offsets, headerPosition: node.attrs.headerPosition as HeaderPosition }
}

const index = new WeakMap<PMNode, ReturnType<typeof indexTable>>()
export function tableIndex(node: PMNode) {
  let info = index.get(node)
  if (!info) {
    info = indexTable(node)
    index.set(node, info)
  }
  return info
}

export function enclosingTable($pos: ResolvedPos) {
  for (let depth = $pos.depth; depth > 0; depth--) {
    const node = $pos.node(depth)
    if (node.type === n.table) return { node, pos: $pos.before(depth) }
  }
  return null
}

export function cellAtPosition($pos: ResolvedPos) {
  for (let depth = $pos.depth; depth > 0; depth--) {
    if (!isCell($pos.node(depth))) continue
    const table = enclosingTable($pos)
    if (!table) return null
    const slot = tableIndex(table.node).byOffset.get($pos.before(depth) - table.pos)
    return slot ? { ...table, slot } : null
  }
  return null
}

export function selectedTable(state: EditorState) {
  const sel = state.selection
  const table = sel instanceof NodeSelection && sel.node.type === n.table
    ? { node: sel.node, pos: sel.from } : enclosingTable(sel.$anchor)
  if (!table) return null
  if (!(sel instanceof NodeSelection && sel.node === table.node) && enclosingTable(sel.$head)?.pos !== table.pos) return null
  const info = tableIndex(table.node)
  const slot = cellAtPosition(sel.$head)?.slot
  return { ...table, ...info, row: slot?.row ?? 0, col: slot?.col ?? 0, slot }
}
export type SelectedTable = NonNullable<ReturnType<typeof selectedTable>>

// Projection and validation share the same rules. Cache by immutable document subtree
// so editing one paragraph does not rescan every table in a large document.
const checked = new WeakSet<PMNode>()
export function checkTableStructure(node: PMNode): void {
  if (checked.has(node)) return
  if (node.type === n.table) {
    node.check()
    const { caption, rows } = tableParts(node)
    const rebuilt = makeTable(node.attrs.anchor, node.attrs.headerPosition, caption, rows, node.attrs)
    if (!rebuilt.eq(node)) throw new RangeError('Inconsistent table header cells or row groups')
  } else if (!node.isTextblock) {
    node.forEach(checkTableStructure)
  }
  checked.add(node)
}
