import { isHistoryTransaction, redoDepth } from 'prosemirror-history'
import { NodeRange, Slice, type Node as PMNode } from 'prosemirror-model'
import { Plugin, TextSelection, type SelectionBookmark, type Transaction } from 'prosemirror-state'
import { AddMarkStep, RemoveMarkStep, ReplaceAroundStep } from 'prosemirror-transform'
import { schema } from './schema.ts'

const n = schema.nodes

export function isList(node: PMNode | null) {
  return node?.type === n.bullet_list || node?.type === n.ordered_list
}

// An empty paragraph is an editable item, even if it has children. Only
// remove a wrapper whose *only* content is one or more nested lists.
function repairItem(tr: Transaction, item: PMNode, pos: number, index: number) {
  if (index > 0) {
    // Append the item's blocks to its previous sibling, keeping their keys.
    tr.join(pos)
  } else if (item.childCount === 1 && item.firstChild!.type === tr.doc.resolve(pos).parent.type) {
    // Promote in place so the outer list keeps its identity.
    const end = pos + item.nodeSize
    tr.step(new ReplaceAroundStep(pos, end, pos + 2, end - 2, Slice.empty, 0, true))
  } else {
    // Unwrap the leading item and its list, leaving later siblings in
    // their original list. A different kind of child list stays separate.
    const start = tr.doc.resolve(pos + 1)
    const end = tr.doc.resolve(pos + item.nodeSize - 1)
    tr.lift(new NodeRange(start, end, start.depth), start.depth - 2)
  }
}

// Use small structural steps so ProseMirror maps positions inside moved
// items, including ranges, without replacing the entire list or document.
function repairOne(tr: Transaction, from: number, to: number) {
  const { doc } = tr
  if (from === to) {
    const { nodeBefore, nodeAfter } = doc.resolve(from)
    if (nodeBefore && isList(nodeBefore) && nodeBefore.type === nodeAfter?.type) {
      tr.join(from)
      return true
    }
  }

  doc.nodesBetween(from, to, (node, pos, parent, index) => {
    if (doc !== tr.doc) return false
    if (!isList(node)) return
    if (index && parent!.child(index - 1).type === node.type) {
      tr.join(pos)
    } else if (parent!.maybeChild(index + 1)?.type === node.type) {
      tr.join(pos + node.nodeSize)
    } else {
      // Include the affected list's existing descendants but don't
      // normalize other lists just because their section changed.
      node.descendants((child, offset, container, i) => {
        if (doc !== tr.doc || child.isTextblock || child.type === n.table) return false
        const at = pos + 1 + offset
        if (child.type === n.list_item && child.childCount && child.children.every(isList)) {
          repairItem(tr, child, at, i)
        } else if (isList(child) && i && container!.child(i - 1).type === child.type) {
          tr.join(at)
        }
        return true
      })
    }
    return false
  })
  return doc !== tr.doc
}

function normalize(tr: Transaction, from: number, to: number) {
  let start = tr.mapping.map(from, -1)
  let end = tr.mapping.map(to, 1)
  // Each repair removes at least one wrapper. Include newly exposed
  // boundaries, for example when lifting the first item splits a list.
  while (repairOne(tr, start, end)) {
    const map = tr.mapping.maps.at(-1)!
    start = map.map(start, -1)
    end = map.map(end, 1)
    map.forEach((_a, _b, left, right) => {
      start = Math.min(start, left)
      end = Math.max(end, right)
    })
  }
}

// ProseMirror normally derives the redo selection from the last step.
// A join may be several items away from the caret. Keep only the list
// selection bookmarks for the current redo branch, never document copies.
// Register after history() so its depth is available during apply.
type ListBookmarks = readonly (SelectionBookmark | null)[]
export const listTreePlugin = new Plugin<ListBookmarks>({
  state: {
    init: () => [],
    apply(tr, bookmarks, before, after) {
      if (!tr.docChanged) return bookmarks
      if (!isHistoryTransaction(tr)) return []
      if (redoDepth(after) < redoDepth(before)) return bookmarks.slice(0, -1)
      const { selection } = before
      const { $head } = selection
      // Moving the caret to an unrelated list before Undo must not
      // redirect Redo to that list.
      const local = selection instanceof TextSelection && $head.node(-1).type === n.list_item &&
        tr.doc.nodeAt(tr.mapping.map($head.before(-2))) !== $head.node(-2)
      return [...bookmarks, local ? selection.getBookmark() : null]
    },
  },
  appendTransaction(transactions, before, after) {
    // Run before identity repair. Undo must be able to restore a legacy
    // list exactly, and selection changes must never rewrite a document.
    const edit = transactions[0]
    if (!edit.docChanged || edit.getMeta('appendedTransaction')) return
    if (isHistoryTransaction(edit)) {
      if (redoDepth(before) <= redoDepth(after)) return
      const next = this.getState(before)?.at(-1)?.resolve(after.doc)
      if (next && !next.eq(after.selection)) return after.tr.setSelection(next)
      return
    }
    const tr = after.tr
    edit.mapping.maps.forEach((map, i) => {
      const rest = edit.mapping.slice(i + 1)
      const step = edit.steps[i]
      if (step instanceof AddMarkStep || step instanceof RemoveMarkStep) {
        normalize(tr, rest.map(step.from, -1), rest.map(step.to, 1))
      }
      map.forEach((_from, _to, from, to) => {
        normalize(tr, rest.map(from, -1), rest.map(to, 1))
      })
    })
    if (!tr.docChanged) return
    if (after.storedMarks) tr.ensureMarks(after.storedMarks)
    return tr
  },
})
