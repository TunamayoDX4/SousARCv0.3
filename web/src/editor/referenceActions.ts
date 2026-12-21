import { NodeSelection, TextSelection, type EditorState } from 'prosemirror-state'
import type { AnyReferenceNode, DocumentExport, RectTarget, Reference, ReferenceTarget, RowTarget } from '../references/types.ts'
import { cellTarget, rectTarget, rowTarget, type GridProposal } from '../references/gridTarget.ts'
import { docToBody, referenceInfo } from './adapter.ts'
import { insertionPoint } from './commands.ts'
import { rangeParent, selectedRange } from './referenceRanges.ts'
import { partialTarget, validBlockReference, validInlineReference } from './referenceSpec.ts'
import { targetIndex } from './referenceTargets.ts'
import { newKey, schema } from './schema.ts'
import { selectedTable } from './tableModel.ts'
import { selectedCellArea } from './tableSelection.ts'

const n = schema.nodes
export type ReferenceAction = Reference['kind'] | 'export' | 'exports' | 'usages' | 'edit' | 'remove' | 'refresh' | 'open'
export type ReferenceRequest = { action: Exclude<ReferenceAction, 'refresh' | 'open' | 'usages'>; state: EditorState }

export function newExportId() {
  // UUIDv7 uses a 48-bit millisecond timestamp, random low bits and the RFC variant.
  const time = Date.now().toString(16).padStart(12, '0')
  return time.slice(0, 8) + '-' + time.slice(8) + '-7' + crypto.randomUUID().slice(15)
}

export function selectedReference({ selection }: EditorState): AnyReferenceNode | undefined {
  if (!(selection instanceof NodeSelection)) return
  const { key, ref } = selection.node.attrs
  if (selection.node.type === n.inline_reference) return { type: 'inline_reference', key, ref }
  if (selection.node.type !== n.block_reference) return
  return { type: 'block_reference', key, ref }
}

// Only replace complete sibling blocks. A text cursor identifies the block for
// export but does not authorize replacing any prose.
function siblingRange({ selection }: EditorState) {
  const { $from, $to } = selection
  if (selection instanceof NodeSelection && selection.node.isBlock && selection.node.type.isInGroup('block')) {
    return { from: selection.from, to: selection.to, parent: $from.parent, nodes: [selection.node] }
  }
  if (!(selection instanceof TextSelection) || !$from.depth || $from.depth !== $to.depth ||
    $from.start(-1) !== $to.start(-1) || $from.index(-1) > $to.index(-1)) return
  if (!selection.empty && ($from.parentOffset || $to.parentOffset !== $to.parent.content.size)) return
  const parent = $from.node(-1)
  const nodes = parent.children.slice($from.index(-1), $to.index(-1) + 1)
  if (!nodes.every(node => node.type.isInGroup('block'))) return
  return { from: $from.before(), to: $to.after(), parent, nodes }
}

function sourceTable(state: EditorState, key: string) {
  const block = targetIndex(docToBody(state.doc)).rows.get(key)?.block
  return block?.type === 'table' ? block : undefined
}

/** Report the inclusive proposed area separately so the UI can confirm expansion. */
export function selectionGridProposal(state: EditorState, kind: 'row'): GridProposal<RowTarget> | undefined
export function selectionGridProposal(state: EditorState, kind: 'rect'): GridProposal<RectTarget> | undefined
export function selectionGridProposal(state: EditorState, kind: 'row' | 'rect'): GridProposal<RowTarget | RectTarget> | undefined
export function selectionGridProposal(state: EditorState, kind: 'row' | 'rect') {
  const table = selectedTable(state)
  if (!table?.slot) return
  const source = sourceTable(state, table.node.attrs.anchor)
  if (!source) return
  const rect = selectedCellArea(state.selection)?.rect
  if (!rect && !state.selection.$from.sameParent(state.selection.$to)) return
  const top = rect?.top ?? table.row, left = rect?.left ?? table.col
  const bottom = rect ? rect.bottom - 1 : top
  if (kind === 'row') return rowTarget(source, top, bottom) ?? undefined
  const right = rect ? rect.right - 1 : left
  return rectTarget(source, { top, left, bottom, right }) ?? undefined
}

type SelectionKind = 'line' | 'range' | 'row' | 'rect' | 'cell' | 'table' | 'blocks'

export function selectionTarget(state: EditorState, kind?: SelectionKind): ReferenceTarget | undefined {
  const { $from, $to, empty } = state.selection
  if (kind === 'line' || kind === 'range' || (!kind && !empty && $from.sameParent($to) && rangeParent($from.parent))) {
    return selectedRange(state, kind === 'line')
  }
  const table = selectedTable(state)
  if (kind === 'row' || kind === 'rect' || (!kind && table && selectedCellArea(state.selection))) {
    const proposal = selectionGridProposal(state, kind === 'row' ? 'row' : 'rect')
    return proposal && !proposal.expanded ? proposal.target : undefined
  }
  if (kind === 'cell' || (!kind && table?.slot)) {
    if (!table?.slot || !$from.sameParent($to)) return
    const source = sourceTable(state, table.node.attrs.anchor)
    return source && (cellTarget(source, table.row, table.col) ?? undefined)
  }
  if (kind === 'table' || (!kind && table)) return table ? { kind: 'table', key: table.node.attrs.anchor } : undefined
  if (!kind && $from.sameParent($to) && ($from.parent.type === n.heading || $from.parent.type === n.root_heading)) {
    return { kind: 'heading', key: $from.node(-1).attrs.anchor }
  }
  const range = siblingRange(state)
  if (!range || range.nodes.length > 128) return
  if (!kind && range.nodes.length === 1 && range.nodes[0].type === n.section) {
    return { kind: 'section', key: range.nodes[0].attrs.anchor }
  }
  const { key, anchor } = range.parent.attrs
  return { kind: 'blocks', parent: key ?? anchor, keys: range.nodes.map(node => node.attrs.key ?? node.attrs.anchor) }
}

const graphemes = new Intl.Segmenter('ja', { granularity: 'grapheme' })

function inlineDestination(state: EditorState, replace: boolean) {
  const { selection, doc } = state
  const { $from, $to, to } = selection
  if (!$from.sameParent($to) || !rangeParent($from.parent)) return
  if (replace && !selectedRange(state)) return
  const from = replace ? selection.from : to
  const { nodeBefore, nodeAfter, parent, parentOffset } = $to
  const ruby = nodeBefore && schema.marks.ruby.isInSet(nodeBefore.marks)
  if (ruby && nodeAfter && ruby.isInSet(nodeAfter.marks)) return
  const text = parent.textBetween(0, parent.content.size, '', '\0')
  if (parentOffset < text.length && graphemes.segment(text).containing(parentOffset)?.index !== parentOffset) return
  const previous = doc.textBetween(from, to)
  const context = doc.textBetween($from.start(), from).trim().slice(-40)
  const label = replace ? '選択範囲を置換' : parent.type === n.paragraph ? '段落内に挿入' : 'セル内に挿入'
  return { from, to, label, previous, context }
}

export function referenceDestination(state: EditorState, replace: boolean, inline = false) {
  const { selection, doc } = state
  if (replace && selection.empty) return
  if (inline) return inlineDestination(state, replace)
  const range = !selection.empty && siblingRange(state)
  const at = range ? (replace ? range : { from: range.to, to: range.to }) : replace ? undefined : insertionPoint(state)
  if (!at) return
  const $from = doc.resolve(at.from), $to = doc.resolve(at.to)
  if (!$from.sameParent($to) || !$from.parent.canReplaceWith($from.index(), $to.index(), n.block_reference)) return
  const { from, to } = at
  const previous = doc.textBetween(from, to, ' / ') || (from === to ? '' : '空のブロック')
  const before = $from.nodeBefore
  const context = before?.textContent.trim().slice(-40)
  const label = replace ? '選択ブロックを置換' : from !== to ? '空の段落に挿入'
    : before?.type === n.table ? '表の後へ' : before?.type === n.paragraph ? '段落の後へ' : 'ブロックの境界に挿入'
  return { from, to, label, previous, context }
}

export function authorReference(state: EditorState, ref: Reference, replace: boolean, inline = false) {
  if (inline ? !validInlineReference(ref) : !validBlockReference(ref)) return
  const at = referenceDestination(state, replace, inline)
  if (!at) return
  const key = (replace && selectedReference(state)?.key) || newKey()
  const type = inline ? n.inline_reference : n.block_reference
  const tr = state.tr.replaceWith(at.from, at.to, type.create({ key, ref }))
  const { count, minimum } = referenceInfo(tr.doc)
  if (count > 512) return
  if (tr.doc.attrs.version < minimum) tr.setDocAttribute('version', minimum)
  return tr.setSelection(NodeSelection.create(tr.doc, at.from))
}

export function prepareReference(state: EditorState, ref: Reference, replace: boolean, inline: boolean) {
  const transaction = authorReference(state, ref, replace, inline)
  if (!transaction) return
  return { transaction, body: docToBody(transaction.doc) }
}

export function removeReference(state: EditorState) {
  return selectedReference(state) ? state.tr.deleteSelection() : undefined
}

export function validExportName(name: string) {
  return !!name.trim() && !/[\p{Cc}\u2028\u2029]/u.test(name) && [...name].length <= 128
}

export function defineExport(state: EditorState, id: string, change: Omit<DocumentExport, 'id'> | null) {
  const metadata = state.doc.attrs.metadata
  const definitions: DocumentExport[] = metadata?.exports ?? []
  const exists = definitions.some(item => item.id === id)
  if (!exists && (!change || definitions.length >= 256)) return
  if (change && !validExportName(change.name)) return
  const exports = !change ? definitions.filter(item => item.id !== id)
    : exists ? definitions.map(item => item.id === id ? { id, ...change } : item) : [...definitions, { id, ...change }]
  const tr = state.tr.setDocAttribute('metadata', { ...metadata, exports })
  const minimum = partialTarget(change?.target) ? 13 : 11
  if (tr.doc.attrs.version < minimum) tr.setDocAttribute('version', minimum)
  return tr
}
