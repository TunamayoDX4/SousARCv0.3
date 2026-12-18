import { GapCursor } from 'prosemirror-gapcursor'
import { closeHistory } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type Selection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { isCell, cellAtPosition } from './tableModel.ts'
import { schema } from './schema.ts'

const n = schema.nodes

/** Both endpoints must belong to the same real cell. */
export function singleCell(selection: Selection) {
  const anchor = cellAtPosition(selection.$anchor)
  const head = cellAtPosition(selection.$head)
  return anchor && head && anchor.pos === head.pos && anchor.slot === head.slot ? head : null
}

/** Split within the cell, including when the cell currently contains only an image. */
export const splitCellParagraph: Command = (state, dispatch) => {
  const { selection } = state
  if (!singleCell(selection)) return false
  if (selection instanceof TextSelection && selection.$from.parent.type === n.paragraph &&
      selection.$to.parent.type === n.paragraph) {
    if (dispatch) {
      const tr = state.tr.deleteSelection()
      const marks = state.storedMarks ?? selection.$from.marks()
      tr.split(tr.selection.from, 1, [{ type: n.paragraph }]).ensureMarks(marks)
      dispatch(closeHistory(tr).scrollIntoView())
    }
    return true
  }
  if (selection instanceof GapCursor || (selection instanceof NodeSelection && selection.node.type === n.image)) {
    if (dispatch) {
      const tr = state.tr.insert(selection.to, n.paragraph.create())
      dispatch(closeHistory(tr.setSelection(TextSelection.create(tr.doc, selection.to + 1))).scrollIntoView())
    }
    return true
  }
  return false
}

/** Handle paragraph edges locally, so the base keymap cannot join or select table structure. */
export function deleteCellBoundary(view: EditorView, backwards: boolean) {
  const { state } = view
  const { selection } = state
  if (selection instanceof GapCursor && isCell(selection.$head.parent)) {
    const neighbor = backwards ? selection.$head.nodeBefore : selection.$head.nodeAfter
    if (neighbor) {
      const pos = backwards ? selection.head - neighbor.nodeSize : selection.head
      const next = neighbor.type === n.image ? NodeSelection.create(state.doc, pos)
        : TextSelection.create(state.doc, pos + (backwards ? neighbor.nodeSize - 1 : 1))
      view.dispatch(state.tr.setSelection(next).scrollIntoView())
    }
    return true
  }
  const cursor = selection instanceof TextSelection && selection.$cursor
  if (!cursor || cursor.parent.type !== n.paragraph || !isCell(cursor.node(-1))) return false
  if (cursor.parentOffset !== (backwards ? 0 : cursor.parent.content.size)) return false

  const edge = state.doc.resolve(backwards ? cursor.before() : cursor.after())
  const neighbor = backwards ? edge.nodeBefore : edge.nodeAfter
  if (!neighbor) return true
  if (neighbor.type === n.paragraph) {
    const tr = state.tr.join(edge.pos)
    view.dispatch(tr.setSelection(TextSelection.create(tr.doc, edge.pos - 1)).scrollIntoView())
    return true
  }

  // First select a neighboring image. Empty paragraphs at image boundaries
  // can be removed without losing the cell's required block content.
  const imagePos = backwards ? edge.pos - neighbor.nodeSize : edge.pos
  const tr = state.tr
  if (!cursor.parent.content.size) tr.delete(cursor.before(), cursor.after())
  view.dispatch(tr.setSelection(NodeSelection.create(tr.doc, tr.mapping.map(imagePos))).scrollIntoView())
  return true
}
