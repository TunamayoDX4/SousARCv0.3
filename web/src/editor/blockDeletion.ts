import { closeHistory } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import { TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { afterBlock } from './blockPosition.ts'
import { schema, unmarkedInline } from './schema.ts'

const n = schema.nodes

export function dispatchBlockChange(view: EditorView, tr: Transaction) {
  view.dispatch(closeHistory(tr).scrollIntoView())
  // Keep subsequent typing separate, including after appended identity repairs.
  view.dispatch(closeHistory(view.state.tr))
}

export function deletableBlock(node: PMNode) {
  return node.type === n.table || node.type === n.code_block || node.type === n.horizontal_rule || node.type === n.image || node.type === n.block_function || unmarkedInline(node)
}

/** Only for a verified menu target, an empty code editor, or a selected block or inline atom. */
export function deleteBlock(view: EditorView, pos: number) {
  if (view.isDestroyed || view.editable === false || view.composing) return false
  const { state } = view
  if (pos < 0 || pos >= state.doc.content.size) return false
  const node = state.doc.nodeAt(pos)
  if (!node || !deletableBlock(node)) return false
  const tr = state.tr.delete(pos, pos + node.nodeSize)
  const next = unmarkedInline(node) ? TextSelection.create(tr.doc, pos) : afterBlock(tr.doc, pos)
  if (next) tr.setSelection(next)
  dispatchBlockChange(view, tr)
  view.focus()
  return true
}
