import { GapCursor } from 'prosemirror-gapcursor'
import type { Node as PMNode, ResolvedPos } from 'prosemirror-model'
import { TextSelection, type Selection } from 'prosemirror-state'
import { schema } from './schema.ts'

/** A non-null fallback means a gap immediately after this node is disabled. */
export function blockEndFallback(node: PMNode | null) {
  const cursor = node?.type.spec.blockEndCursor
  return cursor?.enabled === false ? cursor.fallback : null
}

// Enter from just before (+1) or just after (-1) the node and stop at the first body paragraph.
function paragraphPosition(node: PMNode, pos: number, dir: 1 | -1, skip?: PMNode): number | null {
  if (node === skip) return null
  if (node.type === schema.nodes.paragraph) return pos + dir
  if (node.isTextblock || node.type === schema.nodes.table) return null
  pos += dir
  for (let i = dir === 1 ? 0 : node.childCount - 1; i >= 0 && i < node.childCount; i += dir) {
    const child = node.child(i)
    const found = paragraphPosition(child, pos, dir, skip)
    if (found !== null) return found
    pos += dir * child.nodeSize
  }
  return null
}

/** Find the first or last body paragraph of the adjacent list or list item. */
export function listParagraphCursor($pos: ResolvedPos, edge: 'first' | 'last', skip?: PMNode): TextSelection | null {
  const list = edge === 'first' ? $pos.nodeAfter : $pos.nodeBefore
  if (!list || (list.type !== schema.nodes.list_item && blockEndFallback(list) !== 'lastParagraphEnd')) return null
  const target = paragraphPosition(list, $pos.pos, edge === 'first' ? 1 : -1, skip)
  return target === null ? null : TextSelection.create($pos.doc, target)
}

/** Resolve before removal, while the previous sibling and promoted children are still distinct. */
export function emptyParentDestination(cursor: ResolvedPos) {
  const edge = cursor.doc.resolve(cursor.before(-1))
  return listParagraphCursor(edge, 'last') ?? listParagraphCursor(edge, 'first', cursor.parent)
}

/** A caret at a block boundary, without editing the document just to move there. */
export function afterBlock(doc: PMNode, pos: number): Selection | null {
  const $pos = doc.resolve(pos)
  const fallback = blockEndFallback($pos.nodeBefore)
  if (fallback === 'textEnd') return TextSelection.create(doc, pos - 1)
  if (fallback === 'lastParagraphEnd') {
    const end = listParagraphCursor($pos, 'last')
    if (end) return end
  }
  if ($pos.nodeAfter?.type === schema.nodes.paragraph) return TextSelection.create(doc, pos + 1)
  return fallback === null ? new GapCursor($pos) : null
}
