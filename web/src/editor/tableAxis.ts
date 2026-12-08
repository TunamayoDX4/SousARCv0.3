import { DOMParser, Fragment, Slice, type Node as PMNode } from 'prosemirror-model'
import { NodeSelection, TextSelection, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { freshSlice } from './identity.ts'
import { schema } from './schema.ts'
import type { TableAxis, TableAxisActions, TableAxisTarget } from './tableAxisActions.ts'
import { normalizeTableSlice } from './tableClipboard.ts'
import { blankSlot, buildRows, expansionMessage, maxNewCells, replaceTable } from './tableCommands.ts'
import { showTableFeedback } from './tableFeedback.ts'
import { blankRow, cellAtPosition, cellBoundary, enclosingTable, makeTable, selectedTable, tableIndex,
  type CellSlot, type SelectedTable } from './tableModel.ts'

const directions = {
  row: { coord: 'row', span: 'rowspan', length: 'height', breadth: 'width' },
  column: { coord: 'col', span: 'colspan', length: 'width', breadth: 'height' },
} as const

function target(state: EditorState, pos: number): TableAxisTarget | null {
  if (!Number.isInteger(pos) || pos < 0 || pos > state.doc.content.size) return null
  const $pos = state.doc.resolve(pos)
  const hit = cellAtPosition($pos)
  if (hit) return { tablePos: hit.pos, tableAnchor: hit.node.attrs.anchor, cellKey: hit.slot.cell.attrs.key }
  const selection = state.selection
  let table = enclosingTable($pos)
  if (selection instanceof NodeSelection && selection.node.type === schema.nodes.table &&
      (selection.from === pos || selection.to === pos)) {
    table = { node: selection.node, pos: selection.from }
  } else if ($pos.nodeAfter?.type === schema.nodes.table) {
    table = { node: $pos.nodeAfter, pos }
  }
  return table && !tableIndex(table.node).owners.length
    ? { tablePos: table.pos, tableAnchor: table.node.attrs.anchor, cellKey: null } : null
}

function resolveTarget(state: EditorState, { tablePos, tableAnchor, cellKey }: TableAxisTarget): SelectedTable | null {
  if (!Number.isInteger(tablePos) || tablePos < 0 || tablePos >= state.doc.content.size) return null
  const node = state.doc.nodeAt(tablePos)
  if (node?.type !== schema.nodes.table || node.attrs.anchor !== tableAnchor) return null
  const info = tableIndex(node)
  const slot = info.owners.find(owner => owner.cell.attrs.key === cellKey)
  if (cellKey === null ? info.owners.length > 0 : !slot) return null
  return { node, pos: tablePos, ...info, row: slot?.row ?? 0, col: slot?.col ?? 0, slot }
}

function warn(view: EditorView, table: SelectedTable, message: string, cells = table.slot ? [table.slot] : []) {
  const tr = view.state.tr
  // The toolbar shows feedback for the selected table. A context click may have
  // targeted another table without moving the text selection.
  if (selectedTable(view.state)?.pos !== table.pos) {
    tr.setSelection(table.slot ? TextSelection.create(tr.doc, table.pos + table.offsets.get(table.slot)! + 1) :
      NodeSelection.create(tr.doc, table.pos))
  }
  view.dispatch(showTableFeedback(tr, table, { kind: 'warning', message }, cells).setMeta('addToHistory', false))
  return false
}

function bandAllowed(view: EditorView, table: SelectedTable, axis: TableAxis, forCut: boolean) {
  const { coord, span, length } = directions[axis]
  const line = table[coord]
  if (!table.slot || !table.grid[length]) return false
  const crossing = table.owners.filter(s => s[coord] <= line && line < s[coord] + s[span] && s[span] > 1)
  if (crossing.length) return warn(view, table, '対象の行または列をまたぐ結合セルがあります。先に結合を解除してください。', crossing)
  if (forCut && line === 0) {
    const promoted = table.owners.filter(s => s[coord] === 1 && cellBoundary(table.headerPosition, { ...s, [coord]: 0 }))
    if (promoted.length) return warn(view, table, '切り取り後のヘッダの境界をまたぐ結合セルがあります。', promoted)
  }
  return true
}

function copy(view: EditorView, at: TableAxisTarget, axis: TableAxis, forCut = false): Slice | null {
  const table = resolveTarget(view.state, at)
  if (!table || !bandAllowed(view, table, axis, forCut)) return null
  const rows = axis === 'row' ? [table.rows[table.row]] : table.rows.map((row, i) =>
    schema.nodes.table_row.create(row.attrs, table.grid.byRow[i].filter(s => s.col === table.col).map(s => s.cell)))
  const dropsHeader = axis === 'row' ? table.headerPosition === 'first_row' && table.row > 0 :
    table.headerPosition === 'first_column' && table.col > 0
  return new Slice(Fragment.from(makeTable(null, dropsHeader ? 'none' : table.headerPosition, null, rows)), 0, 0)
}

function remove(view: EditorView, at: TableAxisTarget, axis: TableAxis) {
  const table = resolveTarget(view.state, at)
  if (!table || !bandAllowed(view, table, axis, true)) return false
  const { coord } = directions[axis]
  const line = table[coord]
  const slots = table.owners.filter(s => s[coord] !== line)
    .map(s => s[coord] > line ? { ...s, [coord]: s[coord] - 1 } : s)
  const rows = axis === 'row' ? table.rows.filter((_, i) => i !== line) : table.rows
  const updated = makeTable(table.node.attrs.anchor, table.headerPosition, table.caption, buildRows(rows, slots))
  replaceTable(view.state, view.dispatch, table, updated)
  return true
}

function clipboardTable(view: EditorView, html: string): PMNode | null {
  const doc = view.dom.ownerDocument.implementation.createHTMLDocument('')
  doc.body.innerHTML = html
  if (doc.body.querySelectorAll('table').length !== 1) return null
  // serializeForClipboard puts this on the outer reader-table div. Open text
  // selections can also carry table wrappers, but do not represent a whole band.
  const metadata = doc.body.querySelector('[data-pm-slice]')?.getAttribute('data-pm-slice')
  if (metadata != null && metadata !== '0 0 []') return null
  const { content } = DOMParser.fromSchema(view.state.schema).parseSlice(doc.body)
  if (content.childCount !== 1 || content.firstChild?.type !== schema.nodes.table) return null
  return normalizeTableSlice(new Slice(content, 0, 0)).content.firstChild
}

/** Apply a parsed clipboard band, or insert a blank line when no band was supplied. */
export function insertTableBand(view: EditorView, at: TableAxisTarget, axis: TableAxis, pasted?: PMNode | null) {
  const table = resolveTarget(view.state, at)
  if (!table) return false
  const { coord, span, length, breadth } = directions[axis]
  const line = table[coord]
  const crossing = table.owners.filter(s => s[coord] < line && line < s[coord] + s[span])
  if (crossing.length) return warn(view, table, '挿入位置をまたぐ結合セルがあります。先に結合を解除してください。', crossing)

  let incoming = pasted && tableIndex(pasted)
  if (pasted !== undefined && incoming?.grid[length] !== 1) {
    return warn(view, table, axis === 'row' ? '1行の表をコピーしてから挿入してください。' : '1列の表をコピーしてから挿入してください。')
  }

  const oldBreadth = table.grid[breadth]
  const incomingBreadth = incoming?.grid[breadth] ?? 0
  const newBreadth = Math.max(oldBreadth, incomingBreadth, 1)
  // Count the new band and the rectangular strip required along existing lines before allocating either.
  const padding = newBreadth - incomingBreadth + (newBreadth - oldBreadth) * table.grid[length]
  if (padding + (incoming?.owners.length ?? 0) > maxNewCells) return warn(view, table, expansionMessage)

  if (incoming && pasted) {
    const conflicts = incoming.owners.filter(s => cellBoundary(table.headerPosition, { ...s, [coord]: line }))
    if (conflicts.length) {
      const highlighted = new Set<CellSlot>()
      for (const s of conflicts) {
        const destination = axis === 'row' ? table.grid.at(line, s.col) : table.grid.at(s.row, line)
        if (destination) highlighted.add(destination)
      }
      return warn(view, table, '挿入する結合セルが表のヘッダの境界をまたぎます。', highlighted.size ? [...highlighted] : undefined)
    }
    incoming = tableIndex(freshSlice(new Slice(Fragment.from(pasted), 0, 0)).content.firstChild!)
  }

  const slots = table.owners.map(s => s[coord] >= line ? { ...s, [coord]: s[coord] + 1 } : s)
  for (const s of incoming?.owners ?? []) slots.push({ ...s, [coord]: line })
  function pad(index: number, start: number) {
    for (let i = start; i < newBreadth; i++) {
      slots.push(axis === 'row' ? blankSlot(index, i) : blankSlot(i, index))
    }
  }
  pad(line, incomingBreadth)
  if (newBreadth > oldBreadth) {
    for (let i = 0; i < table.grid[length]; i++) pad(i < line ? i : i + 1, oldBreadth)
  }
  const rows = [...table.rows]
  if (axis === 'row') rows.splice(line, 0, incoming?.rows[0] ?? blankRow(0))
  else while (rows.length < newBreadth) rows.push(blankRow(0))
  const updated = makeTable(table.node.attrs.anchor, table.headerPosition, table.caption, buildRows(rows, slots))
  replaceTable(view.state, view.dispatch, table, updated)
  return true
}

export const tableAxisActions: TableAxisActions = {
  target, copy, remove,
  insert(view, at, axis, html) {
    return insertTableBand(view, at, axis, html === undefined ? undefined : clipboardTable(view, html))
  },
}
