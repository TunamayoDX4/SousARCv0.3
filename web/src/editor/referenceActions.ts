import { NodeSelection, TextSelection, type EditorState } from 'prosemirror-state'
import type { DocumentExport, Reference, ReferenceNode, ReferenceTarget } from '../references/types.ts'
import { referencePositions } from './adapter.ts'
import { insertionPoint } from './commands.ts'
import { newKey, schema } from './schema.ts'
import { selectedTable } from './tableModel.ts'

const n = schema.nodes
export type ReferenceAction = Reference['kind'] | 'export' | 'exports' | 'edit' | 'remove' | 'refresh' | 'open'
export type ReferenceRequest = { action: Exclude<ReferenceAction, 'refresh' | 'open'>; state: EditorState }

export function newExportId() {
  // UUIDv7 uses a 48-bit millisecond timestamp, random low bits and the RFC variant.
  const time = Date.now().toString(16).padStart(12, '0')
  return time.slice(0, 8) + '-' + time.slice(8) + '-7' + crypto.randomUUID().slice(15)
}

export function selectedReference({ selection }: EditorState): ReferenceNode | undefined {
  if (!(selection instanceof NodeSelection) || selection.node.type !== n.block_reference) return
  const { key, ref } = selection.node.attrs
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

export function selectionTarget(state: EditorState): ReferenceTarget | undefined {
  const table = selectedTable(state)
  if (table) return { kind: 'table', key: table.node.attrs.anchor }
  const { $from, $to } = state.selection
  if ($from.sameParent($to) && ($from.parent.type === n.heading || $from.parent.type === n.root_heading)) {
    return { kind: 'heading', key: $from.node(-1).attrs.anchor }
  }
  const range = siblingRange(state)
  if (!range || range.nodes.length > 128) return
  if (range.nodes.length === 1 && range.nodes[0].type === n.section) {
    return { kind: 'section', key: range.nodes[0].attrs.anchor }
  }
  const { key, anchor } = range.parent.attrs
  return { kind: 'blocks', parent: key ?? anchor, keys: range.nodes.map(node => node.attrs.key ?? node.attrs.anchor) }
}

export function referenceDestination(state: EditorState, replace: boolean) {
  const { selection, doc } = state
  if (replace && selection.empty) return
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

export function authorReference(state: EditorState, ref: Reference, replace: boolean) {
  const at = referenceDestination(state, replace)
  if (!at) return
  const key = (replace && selectedReference(state)?.key) || newKey()
  const tr = state.tr.replaceWith(at.from, at.to, n.block_reference.create({ key, ref }))
  if (referencePositions(tr.doc).size > 512) return
  if (tr.doc.attrs.version !== 11) tr.setDocAttribute('version', 11)
  return tr.setSelection(NodeSelection.create(tr.doc, at.from))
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
  if (tr.doc.attrs.version !== 11) tr.setDocAttribute('version', 11)
  return tr
}
