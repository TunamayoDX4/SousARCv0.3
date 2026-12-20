import { closeHistory, isHistoryTransaction } from 'prosemirror-history'
import { Fragment, Slice, type Node as PMNode } from 'prosemirror-model'
import { NodeSelection, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import { dropPoint } from 'prosemirror-transform'
import type { EditorView } from 'prosemirror-view'
import { resultInlines, type FormulaResults } from '../functions/values.ts'
import { functionPositions, inlineNodes } from './adapter.ts'
import { singleCell } from './cellParagraph.ts'
import { schema } from './schema.ts'
import { tableIndex } from './tableModel.ts'
import { tableRange } from './tableSelection.ts'

const n = schema.nodes

export const displayedFunctions = new WeakMap<EditorView, { doc: PMNode; results: FormulaResults }>()

/** A cut must not erase an expression while its projected value is still unavailable. */
export function canCopyFunctions(slice: Slice, view: EditorView) {
  const displayed = displayedFunctions.get(view)
  if (displayed?.doc === view.state.doc) return true
  let ready = true
  slice.content.descendants(node => {
    if (node.type === n.function_cell || node.type === n.function_value) ready = false
    return ready && !node.isTextblock
  })
  return ready
}

// ProseMirror uses the transformed clipboard slice for its internal drag too.
// Only the exact in-memory projection can identify a move. No marker travels in HTML.
const projections = new WeakMap<Slice, { view: EditorView; table?: NodeSelection; ready: boolean }>()

export function copyFunctionValues(slice: Slice, view: EditorView) {
  const projected = projectValues(slice, view)
  if (projected === slice) return slice
  const { selection } = view.state
  const table = selection instanceof NodeSelection && selection.node.type === n.table &&
    slice.content.childCount === 1 && slice.content.firstChild === selection.node ? selection : undefined
  const ready = displayedFunctions.get(view)?.doc === view.state.doc
  // Pending drags can still move locally, but must not export a table with blank results.
  const transfer = ready ? projected : new Slice(Fragment.empty, 0, 0)
  projections.set(transfer, { view, table, ready })
  return transfer
}

export function handleFunctionDrop(view: EditorView, event: DragEvent, _slice: Slice, moved: boolean) {
  const source = view.dragging && projections.get(view.dragging.slice)
  if (!source) return false
  if (!moved) return !source.ready // Ready copies follow the ordinary rekeying path.
  const { table } = source
  const { state } = view
  if (source.view !== view || !table || table.$from.doc !== state.doc || !table.eq(state.selection)) return true
  const hit = view.posAtCoords({ left: event.clientX, top: event.clientY })
  if (!hit) return true
  const target = dropPoint(state.doc, hit.pos, table.content())
  if (target == null || (target >= table.from && target <= table.to)) return true

  // Require an exact block insertion, without schema fitting or partial deletion.
  const { $from } = table
  if (!$from.parent.canReplace($from.index(), $from.index() + 1)) return true
  const tr = closeHistory(state.tr).delete(table.from, table.to)
  const at = tr.mapping.map(target)
  const point = tr.doc.resolve(at)
  if (!point.parent.canReplaceWith(point.index(), point.index(), n.table)) return true
  tr.insert(at, table.node)
  tr.setSelection(NodeSelection.create(tr.doc, at))
  view.focus()
  view.dispatch(tr.setMeta('uiEvent', 'drop').setMeta('ssdfTableEdit', true).scrollIntoView())
  return true
}

/** Copy the projection of this exact snapshot, never an executable element or a stale value. */
function projectValues(slice: Slice, view: EditorView) {
  const displayed = displayedFunctions.get(view)
  const results = displayed?.doc === view.state.doc ? displayed?.results : undefined
  function value(cell?: PMNode) {
    const result = cell && results?.[cell.attrs.key]
    return result?.kind === 'error' ? [schema.text(result.message)] : inlineNodes(resultInlines(result))
  }
  if (slice.content.childCount === 1 && slice.content.firstChild?.type === n.function_value) {
    return new Slice(Fragment.fromArray(value(singleCell(view.state.selection)?.slot.cell)), 0, 0)
  }
  function project(fragment: Fragment) {
    let next = fragment
    fragment.forEach((child, _offset, index) => {
      if (child.type === n.function_cell) {
        next = next.replaceChild(index, n.table_cell.create(child.attrs, value(child)))
      } else if (!child.isLeaf && !child.isTextblock) {
        const content = project(child.content)
        if (content !== child.content) next = next.replaceChild(index, child.copy(content))
      }
    })
    return next
  }
  const content = project(slice.content)
  return content === slice.content ? slice : new Slice(content, slice.openStart, slice.openEnd)
}

/** Replace whole function owners, preserving spans, identity and the normal rectangle paste policy. */
export function replaceSelectedFunctions(state: EditorState, content = Slice.empty) {
  const area = tableRange(state.selection)?.area
  const hit = singleCell(state.selection)
  const head = area?.head ?? hit?.slot
  if (!head || area?.rect.partial.length) return null
  const cells = area?.rect.cells ?? [head]
  if (!cells.some(s => s.cell.type === n.function_cell)) return null
  const table = area?.table ?? tableIndex(hit!.node)
  const pos = area?.pos ?? hit!.pos
  const tr = closeHistory(state.tr)
  // Owners are in document order. Edit from the end so earlier offsets remain valid.
  for (let i = cells.length - 1; i >= 0; i--) {
    const slot = cells[i], at = pos + table.offsets.get(slot)!
    const { cell } = slot
    const type = cell.type === n.function_cell ? n.table_cell : cell.type
    tr.replaceWith(at, at + cell.nodeSize, type.create(cell.attrs, slot === head ? content.content : null))
  }
  const end = tr.mapping.map(pos + table.offsets.get(head)!) + 1 + content.content.size
  return tr.setSelection(TextSelection.create(tr.doc, end)).setMeta('ssdfTableEdit', true)
}

/** Also protects row/column removal, cut and block deletion. Merge has its own content confirmation. */
export function confirmFunctionLoss(view: EditorView, tr: Transaction) {
  if (!tr.docChanged || tr.getMeta('ssdfFunctionReplace') || isHistoryTransaction(tr)) return true
  const before = functionPositions(tr.before)
  if (!before.size) return true
  const after = functionPositions(tr.doc)
  let lost = 0
  for (const key of before.keys()) if (!after.has(key)) lost++
  if (!lost) return true
  const action = tr.getMeta('uiEvent') === 'paste' ? '通常セルに置き換えて貼り付けますか？' : '操作を続けますか？'
  return view.dom.ownerDocument.defaultView?.confirm(`関数セル${lost}件の式が失われます。${action}`) ?? false
}
