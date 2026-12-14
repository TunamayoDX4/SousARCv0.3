import type { ResolvedPos } from 'prosemirror-model'
import { liftListItem } from 'prosemirror-schema-list'
import { Selection, TextSelection } from 'prosemirror-state'
import { liftTarget } from 'prosemirror-transform'
import type { EditorView } from 'prosemirror-view'
import { dispatchBlockChange } from './blockDeletion.ts'
import { listParagraphCursor } from './blockPosition.ts'
import { isList } from './listTree.ts'
import { schema } from './schema.ts'

const n = schema.nodes
const outdentListItem = liftListItem(n.list_item)

export function enterListItem(view: EditorView) {
  const { state } = view
  const tr = state.tr.deleteSelection()
  const { $from } = tr.selection
  // At the end of the body, insert after the whole subtree. A split
  // inside the body still carries the suffix and later blocks with it.
  if ($from.pos === $from.end() && $from.node(-1).children.slice($from.indexAfter(-1)).every(isList)) {
    const pos = $from.after(-1)
    tr.insert(pos, n.list_item.create(null, n.paragraph.create()))
    tr.setSelection(TextSelection.create(tr.doc, pos + 2))
  } else {
    tr.split($from.pos, 2, [{ type: n.list_item }, { type: n.paragraph }])
  }
  dispatchBlockChange(view, tr.ensureMarks(state.storedMarks ?? state.selection.$from.marks()))
  return true
}

// Stay inside the item on this side of the boundary. Code and table
// cells are text positions too, but are not body paragraphs.
function itemParagraph(boundary: ResolvedPos, backwards: boolean) {
  const item = backwards ? boundary.nodeBefore : boundary.nodeAfter
  if (!item) return null
  const start = backwards ? boundary.pos - item.nodeSize : boundary.pos
  let target: number | null = null
  item.descendants((node, offset) => {
    if (!backwards && target !== null) return false
    if (node.type === n.paragraph) target = start + 2 + offset + (backwards ? node.content.size : 0)
    return !node.isTextblock && node.type !== n.table
  })
  return target === null ? null : TextSelection.create(boundary.doc, target)
}

export function backspaceEmptyItem(view: EditorView, cursor: ResolvedPos) {
  const { state } = view
  if (cursor.node(-1).childCount > 1) {
    // listTreePlugin moves the children and maps this selection with them.
    const tr = state.tr.delete(cursor.before(), cursor.after())
    const boundary = tr.doc.resolve(cursor.before(-1))
    const next = itemParagraph(boundary, true) ?? itemParagraph(boundary, false)
    if (next) tr.setSelection(next)
    dispatchBlockChange(view, tr)
    return true
  }
  if (cursor.node(-3).type === n.list_item) {
    return outdentListItem(state, tr => dispatchBlockChange(view, tr))
  }

  const list = cursor.node(-2)
  const itemIndex = cursor.index(-2)
  if (itemIndex > 0 && itemIndex < list.childCount - 1) {
    const from = cursor.before(-1)
    const tr = state.tr.delete(from, cursor.after(-1))
    const previous = Selection.findFrom(tr.doc.resolve(from), -1, true)
    if (!previous) return false
    dispatchBlockChange(view, tr.setSelection(previous))
    return true
  }

  const range = cursor.blockRange()
  const target = range && liftTarget(range)
  if (!range || target === null) return false
  dispatchBlockChange(view, state.tr.lift(range, target))
  return true
}

export function deleteListBoundary(view: EditorView, backwards: boolean) {
  const { state } = view
  const cursor = state.selection instanceof TextSelection && state.selection.$cursor
  if (!cursor || cursor.parent.type !== n.paragraph ||
      cursor.pos !== (backwards ? cursor.start() : cursor.end())) return false

  // Walk out of completed lists until we see the adjacent block or item.
  let edge = state.doc.resolve(backwards ? cursor.before() : cursor.after())
  let other = backwards ? edge.nodeBefore : edge.nodeAfter
  while (!other && (edge.parent.type === n.list_item || isList(edge.parent))) {
    edge = state.doc.resolve(backwards ? edge.before() : edge.after())
    other = backwards ? edge.nodeBefore : edge.nodeAfter
  }
  // At an outer list edge the base keymap could lift a non-empty item
  // into its surrounding section or quote, even without a destination.
  const crossedItem = edge.depth < cursor.depth - 1
  if (!other) return crossedItem

  let next: TextSelection | null
  if (other.type === n.list_item) {
    // Only remove both pairs of boundaries when the actual paragraphs
    // touch across two sibling items. A trailing child list intervenes.
    if (edge.depth === cursor.depth - 2 && edge.nodeBefore?.lastChild?.type === n.paragraph &&
        edge.nodeAfter?.firstChild?.type === n.paragraph) {
      dispatchBlockChange(view, state.tr.join(edge.pos, 2))
      return true
    }
    next = itemParagraph(edge, backwards)
  } else if (isList(other)) {
    next = listParagraphCursor(edge, backwards ? 'last' : 'first')
  } else if (other.type === n.paragraph && crossedItem) {
    next = TextSelection.create(state.doc, edge.pos + (backwards ? -1 : 1))
  } else {
    return crossedItem
  }
  if (next) view.dispatch(state.tr.setSelection(next).scrollIntoView())
  return true
}
