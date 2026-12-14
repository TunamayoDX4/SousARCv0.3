import { isHistoryTransaction, redoDepth } from 'prosemirror-history'
import { NodeRange, Slice, type Node as PMNode } from 'prosemirror-model'
import { Plugin, TextSelection, type Transaction } from 'prosemirror-state'
import { AddMarkStep, RemoveMarkStep, ReplaceAroundStep, ReplaceStep } from 'prosemirror-transform'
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

export const listTreePlugin = new Plugin({
  appendTransaction(transactions, before, after) {
    // Run before identity repair. Undo must be able to restore a legacy
    // list exactly, and selection changes must never rewrite a document.
    const edit = transactions[0]
    if (!edit.docChanged || edit.getMeta('appendedTransaction')) return
    if (isHistoryTransaction(edit)) {
      // Redo normally selects the last changed boundary, which may be
      // a different item when list joins followed an inline edit.
      const first = edit.steps[0]
      if (redoDepth(before) > redoDepth(after) && edit.steps.length > 1 && first instanceof ReplaceStep) {
        const start = before.doc.resolve(first.from)
        if (start.parent.type === n.paragraph && start.node(-1).type === n.list_item &&
            start.sameParent(before.doc.resolve(first.to))) {
          const pos = edit.mapping.map(first.to)
          if (after.doc.resolve(pos).parent.type === n.paragraph && pos !== after.selection.head) {
            return after.tr.setSelection(TextSelection.create(after.doc, pos))
          }
        }
      }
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
