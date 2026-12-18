import { TextSelection, type Selection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { isCell, cellAtPosition } from './tableModel.ts'

/** Both endpoints must belong to the same real cell. */
export function singleCell(selection: Selection) {
  const anchor = cellAtPosition(selection.$anchor)
  const head = cellAtPosition(selection.$head)
  return anchor && head && anchor.pos === head.pos && anchor.slot === head.slot ? head : null
}

/** Keep deletion at a cell edge from joining or selecting table structure. */
export function deleteCellBoundary(view: EditorView, backwards: boolean) {
  const { selection } = view.state
  const cursor = selection instanceof TextSelection && selection.$cursor
  return !!cursor && isCell(cursor.parent) &&
    cursor.parentOffset === (backwards ? 0 : cursor.parent.content.size)
}
