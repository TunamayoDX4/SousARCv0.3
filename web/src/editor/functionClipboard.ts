import { closeHistory, isHistoryTransaction } from 'prosemirror-history'
import { Fragment, Slice, type Node as PMNode } from 'prosemirror-model'
import { NodeSelection, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import { dropPoint } from 'prosemirror-transform'
import type { EditorView } from 'prosemirror-view'
import { resultInlines, type FormulaResults } from '../functions/values.ts'
import { isRegion, readRegion, resultReferences } from './functionRegion.ts'
import { blockNode, functionPositions, inlineNodes } from './adapter.ts'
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
    if (isRegion(node) || node.type === n.function_cell || node.type === n.function_value) ready = false
    return ready && (!node.isTextblock || node.type === n.paragraph)
  })
  return ready
}

// ProseMirror uses the transformed clipboard slice for its internal drag too.
// Only the exact in-memory projection can identify a move. No marker travels in HTML.
const projections = new WeakMap<Slice, { view: EditorView; selection?: NodeSelection; ready: boolean }>()

export function copyFunctionValues(slice: Slice, view: EditorView) {
  const projected = projectValues(slice, view)
  if (projected === slice) return slice
  const { selection } = view.state
  const owner = selection instanceof NodeSelection && (selection.node.type === n.table || isRegion(selection.node)) &&
    slice.content.childCount === 1 && slice.content.firstChild === selection.node ? selection : undefined
  const ready = displayedFunctions.get(view)?.doc === view.state.doc
  // Pending drags can still move locally, but must not export a table with blank results.
  const transfer = ready ? projected : new Slice(Fragment.empty, 0, 0)
  projections.set(transfer, { view, selection: owner, ready })
  return transfer
}

export function handleFunctionDrop(view: EditorView, event: DragEvent, _slice: Slice, moved: boolean) {
  const source = view.dragging && projections.get(view.dragging.slice)
  if (!source) return false
  if (!moved) return !source.ready // Ready copies follow the ordinary rekeying path.
  const { selection } = source
  const { state } = view
  if (source.view !== view || !selection || selection.$from.doc !== state.doc || !selection.eq(state.selection)) return true
  const hit = view.posAtCoords({ left: event.clientX, top: event.clientY })
  if (!hit) return true
  const target = dropPoint(state.doc, hit.pos, selection.content())
  if (target == null || (target >= selection.from && target <= selection.to)) return true

  // Require an exact insertion, without schema fitting or partial deletion.
  const { $from, node } = selection
  if (!$from.parent.canReplace($from.index(), $from.index() + 1)) return true
  const tr = closeHistory(state.tr).delete(selection.from, selection.to)
  const at = tr.mapping.map(target)
  const point = tr.doc.resolve(at)
  if (!point.parent.canReplaceWith(point.index(), point.index(), node.type)) return true
  tr.insert(at, node)
  tr.setSelection(NodeSelection.create(tr.doc, at))
  view.focus()
  if (node.type === n.table) tr.setMeta('ssdfTableEdit', true)
  view.dispatch(tr.setMeta('uiEvent', 'drop').scrollIntoView())
  return true
}

/** Copy the projection of this exact snapshot, never an executable element or a stale value. */
function projectValues(slice: Slice, view: EditorView) {
  const displayed = displayedFunctions.get(view)
  const results = displayed?.doc === view.state.doc ? displayed?.results : undefined
  function value(key?: string) {
    const result = key ? results?.[key] : undefined
    return result?.kind === 'error' ? [schema.text(result.message)] : inlineNodes(resultInlines(result))
  }
  if (slice.content.childCount === 1 && slice.content.firstChild?.type === n.function_value) {
    return new Slice(Fragment.fromArray(value(singleCell(view.state.selection)?.slot.cell.attrs.key)), 0, 0)
  }
  // External block values may include whole tables and sections. Preserve
  // layout while discarding display identities and any executable atoms.
  function staticValue(node: PMNode): PMNode {
    if (isRegion(node) || node.type === n.block_reference || node.type === n.inline_reference) {
      return node.isInline ? schema.text('［参照］') : n.paragraph.create()
    }
    if (node.type === n.function_cell) return n.table_cell.create({ ...node.attrs, key: null })
    if (node.isText) return node
    const attrs = { ...node.attrs }
    if ('key' in attrs) attrs.key = null
    if ('anchor' in attrs) attrs.anchor = null
    if ('tableId' in attrs) attrs.tableId = null
    return node.type.create(attrs, node.children.map(staticValue), node.marks)
  }
  function project(fragment: Fragment): Fragment {
    let changed = false
    const children = fragment.content.flatMap((child): PMNode[] => {
      if (isRegion(child)) {
        changed = true
        return readRegion(child).outputs.flatMap(({ key }) => {
          if (child.isInline) return value(key)
          const result = results?.[key]
          return result?.kind === 'blocks' ? result.children.map(block => staticValue(blockNode(block))) :
            [n.paragraph.create(null, value(key))]
        })
      }
      if (child.type === n.function_cell) {
        changed = true
        return [n.table_cell.create(child.attrs, value(child.attrs.key))]
      }
      if (!child.isLeaf && (!child.isTextblock || child.type === n.paragraph)) {
        const content = project(child.content)
        if (content !== child.content) {
          changed = true
          return [child.copy(content)]
        }
      }
      return [child]
    })
    return changed ? Fragment.fromArray(children) : fragment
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
  let cells = 0
  const lost = new Map<string, string>()
  for (const [key, pos] of before) {
    if (after.has(key)) continue
    const node = tr.before.nodeAt(pos)
    if (node?.type === n.function_value) cells++
    else if (node && isRegion(node)) lost.set(key, node.attrs.key)
  }
  if (!cells && !lost.size) return true
  const action = !lost.size && tr.getMeta('uiEvent') === 'paste' ? '通常セルに置き換えて貼り付けますか？' : '操作を続けますか？'
  const what = [cells && `関数セル${cells}件`, lost.size && `本文関数の出力${lost.size}件`].filter(Boolean).join('と')
  const usages = lost.size ? outputUsages(tr.doc, lost) : []
  const warning = usages.length ? '\n参照している式　' + usages.join('、') : ''
  return view.dom.ownerDocument.defaultView?.confirm(`${what}の式が失われます。${action}${warning}`) ?? false
}

// Both keys identify an output, even if the consumer's expected type has changed.
export function outputUsages(doc: PMNode, owners: ReadonlyMap<string, string>) {
  const usages: string[] = []
  function check(source: string, label: string) {
    for (const { region, output } of resultReferences(source)) {
      if (owners.get(output) === region) {
        usages.push(label)
        break
      }
    }
  }
  doc.descendants(node => {
    if (node.type === n.function_cell) check(node.attrs.formula.source, '関数セル ' + node.attrs.key)
    if (isRegion(node)) {
      const region = readRegion(node)
      for (const output of region.outputs) check(output.formula.source,
        (region.name ?? region.key) + ' › ' + (output.name ?? output.key))
    }
    return !node.isTextblock || node.type === n.paragraph
  })
  const exports = doc.attrs.metadata?.exports as import('../references/types.ts').DocumentExport[] | undefined
  for (const { name, target } of exports ?? []) {
    if (target.kind === 'result' && owners.get(target.output) === target.region) usages.push('輸出「' + name + '」')
  }
  return usages
}
