import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, Selection, TextSelection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { isCell, selectedTable, type CellSlot, type SelectedTable } from './tableModel.ts'
import { TableRangeSelection } from './tableSelection.ts'

type Step = -1 | 1
type Direction = 'up' | 'down' | 'left' | 'right'
const arrowDirections = new Map<string, Direction>([
  ['ArrowUp', 'up'], ['ArrowDown', 'down'], ['ArrowLeft', 'left'], ['ArrowRight', 'right'],
])

export function tableArrowDirection(event: KeyboardEvent) {
  if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return
  return arrowDirections.get(event.key)
}

export function isTableCellSelection(selection: Selection) {
  return selection instanceof TableRangeSelection ||
    (selection.$anchor.sameParent(selection.$head) && isCell(selection.$head.parent))
}

function verticalCell(table: SelectedTable, cell: CellSlot, step: Step) {
  return table.grid.at(cell.row + (step === 1 ? cell.rowspan : -1), cell.col)
}

function cellStart(table: SelectedTable, cell: CellSlot) {
  return table.pos + table.offsets.get(cell)! + 1
}

function select(view: EditorView, selection: Selection) {
  view.dispatch(view.state.tr.setSelection(selection).scrollIntoView())
  return true
}

export function moveTableRow(view: EditorView, step: Step) {
  const table = selectedTable(view.state)
  if (!table?.slot) return
  const next = verticalCell(table, table.slot, step)
  if (next) select(view, TextSelection.create(view.state.doc, cellStart(table, next)))
}

function adjacentSelection(doc: PMNode, table: SelectedTable, step: Step) {
  let edge = doc.resolve(table.pos + (step === 1 ? table.node.nodeSize : 0))
  for (;;) {
    const block = step === 1 ? edge.nodeAfter : edge.nodeBefore
    if (block) {
      const start = step === 1 ? edge.pos : edge.pos - block.nodeSize
      const next = Selection.findFrom(edge, step)
      if (next && next.from >= start && next.to <= start + block.nodeSize) return next
      // An empty container may have no text cursor. Stop on it instead of skipping it.
      return NodeSelection.isSelectable(block) ? NodeSelection.create(doc, start) : null
    }
    if (!edge.depth) return null
    edge = doc.resolve(step === 1 ? edge.after() : edge.before())
  }
}

function verticalCaret(view: EditorView, start: number, end: number, step: Step) {
  const edge = step === 1 ? start : end
  const cell = view.nodeDOM(start - 1)
  if (start === end || !(cell instanceof HTMLElement)) return edge
  const bounds = cell.getBoundingClientRect()
  const line = view.coordsAtPos(edge)
  const x = view.coordsAtPos(view.state.selection.head).left
  const left = Math.max(bounds.left + 1, Math.min(x, bounds.right - 1))
  const top = (line.top + line.bottom) / 2
  const hit = view.posAtCoords({ left, top })
  if (!hit || hit.pos < start || hit.pos > end) return edge
  const caret = view.coordsAtPos(hit.pos)
  return caret.top <= top && top <= caret.bottom ? hit.pos : edge
}

export function moveTableArrow(view: EditorView, direction: Direction) {
  const { state } = view
  const { selection } = state
  if (!isTableCellSelection(selection)) return false
  const step = direction === 'down' || direction === 'right' ? 1 : -1
  if (selection instanceof TableRangeSelection) return select(view, TextSelection.create(state.doc, selection.head))
  if (!(selection instanceof TextSelection)) return false
  if (!selection.empty) return select(view, TextSelection.create(state.doc, step === 1 ? selection.to : selection.from))

  const table = selectedTable(state)
  if (!table?.slot || !view.endOfTextblock(direction)) return false
  const vertical = direction === 'up' || direction === 'down'
  const next = vertical ? verticalCell(table, table.slot, step) : table.owners[table.owners.indexOf(table.slot) + step]
  if (next) {
    const start = cellStart(table, next)
    const end = start + next.cell.content.size
    const pos = vertical ? verticalCaret(view, start, end, step) : step === 1 ? start : end
    return select(view, TextSelection.create(state.doc, pos))
  }
  const outside = adjacentSelection(state.doc, table, step)
  if (outside) select(view, outside)
  return true
}
