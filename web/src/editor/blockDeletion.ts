import { closeHistory } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import { Selection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { afterBlock } from './blockPosition.ts'
import { schema } from './schema.ts'

const n = schema.nodes

export function dispatchBlockChange(view: EditorView, tr: Transaction) {
  view.dispatch(closeHistory(tr).scrollIntoView())
  // Keep subsequent typing separate, including after appended identity repairs.
  view.dispatch(closeHistory(view.state.tr))
}

export function deletableBlock(node: PMNode) {
  return node.type === n.table || node.type === n.code_block || node.type === n.horizontal_rule
}

/** Only for a verified menu target, an empty code editor, or a selected block. */
export function deleteBlock(view: EditorView, pos: number) {
  if (view.isDestroyed || view.editable === false || view.composing) return false
  const { state } = view
  if (pos < 0 || pos >= state.doc.content.size) return false
  const node = state.doc.nodeAt(pos)
  if (!node || !deletableBlock(node)) return false
  const tr = state.tr.delete(pos, pos + node.nodeSize)
  const boundary = tr.doc.resolve(pos)
  const previous = boundary.nodeBefore
  // Don't put the next keystroke inside the mandatory heading, table or code.
  tr.setSelection(previous?.type === n.paragraph
    ? Selection.near(boundary, -1) : afterBlock(tr.doc, pos))
  dispatchBlockChange(view, tr)
  view.focus()
  return true
}
