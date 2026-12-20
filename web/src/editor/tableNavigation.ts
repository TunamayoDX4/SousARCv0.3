import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, Selection, TextSelection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { singleCell } from './cellParagraph.ts'
import { cellStartSelection } from './tableCellContent.ts'
import { schema } from './schema.ts'
import { selectedTable, type CellSlot, type SelectedTable } from './tableModel.ts'
import { cellPointSelection, TableRangeSelection } from './tableSelection.ts'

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
    !!singleCell(selection)
}

function verticalCell(table: SelectedTable, cell: CellSlot, step: Step) {
  return table.grid.at(cell.row + (step === 1 ? cell.rowspan : -1), cell.col)
}

function cellPosition(table: SelectedTable, cell: CellSlot) {
  return table.pos + table.offsets.get(cell)!
}

function select(view: EditorView, selection: Selection) {
  view.dispatch(view.state.tr.setSelection(selection).scrollIntoView())
  return true
}

export function moveTableRow(view: EditorView, step: Step) {
  const table = selectedTable(view.state)
  if (!table?.slot) return
  const next = verticalCell(table, table.slot, step)
  if (next) select(view, cellStartSelection(view.state.doc, cellPosition(table, next)))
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

function cellEdge(doc: PMNode, pos: number, cell: PMNode, step: Step) {
  if (step === 1 || cell.type === schema.nodes.function_cell) return cellStartSelection(doc, pos)
  const end = pos + cell.nodeSize - 1
  return cell.lastChild?.type === schema.nodes.inline_image
    ? NodeSelection.create(doc, end - cell.lastChild.nodeSize)
    : TextSelection.create(doc, end)
}

// Allow caret positions on both sides of an inline image in a cell or paragraph.
export function moveInlineImageArrow(view: EditorView, direction: Direction) {
  if (direction !== 'left' && direction !== 'right') return false
  const { doc, selection } = view.state
  const right = direction === 'right'
  if (selection instanceof NodeSelection && selection.node.type === schema.nodes.inline_image) {
    return select(view, TextSelection.create(doc, right ? selection.to : selection.from))
  }
  const cursor = selection instanceof TextSelection && selection.$cursor
  if (!cursor || cursor.textOffset) return false
  const node = right ? cursor.nodeAfter : cursor.nodeBefore
  if (node?.type !== schema.nodes.inline_image) return false
  return select(view, NodeSelection.create(doc, right ? cursor.pos : cursor.pos - node.nodeSize))
}

function verticalCaret(view: EditorView, target: Selection, cellPos: number) {
  if (!(target instanceof TextSelection)) return target
  const { $head } = target
  const cell = view.nodeDOM(cellPos)
  if (!$head.parent.content.size || !cell || !(cell instanceof HTMLElement)) return target
  const bounds = cell.getBoundingClientRect()
  const line = view.coordsAtPos(target.head)
  const x = view.coordsAtPos(view.state.selection.head).left
  const left = Math.max(bounds.left + 1, Math.min(x, bounds.right - 1))
  const top = (line.top + line.bottom) / 2
  const hit = view.posAtCoords({ left, top })
  if (!hit || hit.pos < $head.start() || hit.pos > $head.end()) return target
  const caret = view.coordsAtPos(hit.pos)
  return caret.top <= top && top <= caret.bottom ? TextSelection.create(view.state.doc, hit.pos) : target
}

export function moveTableArrow(view: EditorView, direction: Direction) {
  const { state } = view
  const { selection } = state
  if (!isTableCellSelection(selection)) return false
  const step = direction === 'down' || direction === 'right' ? 1 : -1
  const table = selectedTable(state)
  if (!table?.slot) return false
  const cellPos = cellPosition(table, table.slot)
  if (selection instanceof TableRangeSelection) {
    const head = selection.$head.parent.isTextblock ? cellPointSelection(selection.$head)
      : cellStartSelection(state.doc, cellPos)
    return select(view, head)
  }
  if (selection instanceof TextSelection) {
    if (!selection.empty) return select(view, TextSelection.create(state.doc, step === 1 ? selection.to : selection.from))
    if (!view.endOfTextblock(direction)) return false
  } else if (!(selection instanceof NodeSelection && (selection.node.type === schema.nodes.function_value ||
      (selection.node.type === schema.nodes.inline_image && view.endOfTextblock(direction))))) return false

  const vertical = direction === 'up' || direction === 'down'
  const next = vertical ? verticalCell(table, table.slot, step) : table.owners[table.owners.indexOf(table.slot) + step]
  if (next) {
    const pos = cellPosition(table, next)
    const target = cellEdge(state.doc, pos, next.cell, step)
    return select(view, vertical ? verticalCaret(view, target, pos) : target)
  }
  const outside = adjacentSelection(state.doc, table, step)
  if (outside) select(view, outside)
  return true
}
