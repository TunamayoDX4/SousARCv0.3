import { isHistoryTransaction } from 'prosemirror-history'
import type { Mark, Node as PMNode } from 'prosemirror-model'
import type { EditorState, Transaction } from 'prosemirror-state'
import type { Mapping } from 'prosemirror-transform'
import type { EditableBody } from '../reader/types.ts'
import { lineTarget, rangeFromOffsets, rangeOffsets } from '../references/rangeTarget.ts'
import type { DocumentExport, RangeTarget } from '../references/types.ts'
import { docToBody } from './adapter.ts'
import { newKey, schema } from './schema.ts'

export function rangeParent(node: PMNode) {
  const n = schema.nodes
  return node.type === n.paragraph || node.type === n.table_cell || node.type === n.table_header
}

const graphemes = new Intl.Segmenter('ja', { granularity: 'grapheme' })

// PM represents ruby by a mark over the whole base, and empty SSDF leaves by
// placeholders. Match the authored text in rangeTarget, including LF and atoms.
function coordinates(parent: PMNode) {
  type Span = { from: number; to: number; start: number; end: number; ruby?: Mark }
  const spans: Span[] = []
  let text = ''
  parent.forEach((node, from) => {
    const ruby = schema.marks.ruby.isInSet(node.marks)
    const last = spans.at(-1)
    if (ruby && last?.ruby?.eq(ruby)) {
      last.to += node.nodeSize
      return
    }
    const start = text.length
    if (ruby) text += '\0'
    else if (node.type === schema.nodes.hard_break) text += '\n'
    else if (node.type !== schema.nodes.empty_inline) text += node.text ?? '\0'
    spans.push({ from, to: from + node.nodeSize, start, end: text.length, ruby })
  })
  return {
    text,
    authored(pos: number, line = false) {
      if (pos === parent.content.size) return text.length
      const span = spans.find(s => s.from <= pos && pos < s.to)
      if (!span) return
      if (span.ruby && pos > span.from) return line ? span.start : undefined
      return span.start + pos - span.from
    },
    editor(at: number, start: boolean) {
      const span = spans.find(s => start ? s.start <= at && at < s.end : s.start < at && at <= s.end)
      if (!span) return
      return at === span.end ? span.to : span.from + at - span.start
    },
  }
}

export function inlineBoundary(parent: PMNode, pos: number) {
  const coords = coordinates(parent)
  const at = coords.authored(pos)
  return at !== undefined && (at === coords.text.length || graphemes.segment(coords.text).containing(at)?.index === at)
}

function targetBetween(body: EditableBody, parent: PMNode, from: number, to: number) {
  const coords = coordinates(parent)
  const left = coords.authored(from), right = coords.authored(to)
  if (left === undefined || right === undefined) return
  return rangeFromOffsets(body, parent.attrs.key, left, right)
}

export function selectedRange({ doc, selection }: EditorState, line = false) {
  const { $from, $to, $head } = selection
  if (!$from.sameParent($to) || !rangeParent($from.parent)) return
  const parent = $from.parent
  if (line) {
    const at = coordinates(parent).authored($head.parentOffset, true)
    if (at !== undefined) return lineTarget(docToBody(doc), parent.attrs.key, at)
    return
  }
  if (selection.empty) return
  return targetBetween(docToBody(doc), parent, $from.parentOffset, $to.parentOffset)
}

function parents(doc: PMNode, keys: Set<string>) {
  const result = new Map<string, { node: PMNode; start: number }>()
  doc.descendants((node, pos) => {
    if (rangeParent(node) && keys.has(node.attrs.key)) result.set(node.attrs.key, { node, start: pos + 1 })
    return !node.isTextblock
  })
  return result
}

function sameRange(a: RangeTarget, b: RangeTarget) {
  return a.start.key === b.start.key && a.start.offset === b.start.offset &&
    a.end.key === b.end.key && a.end.offset === b.end.offset
}

// Run after identity repair, in the same history event as the user's edit.
// Undo/redo already restore the precise metadata, including detached targets.
export function mapRangeExports(tr: Transaction, before: PMNode, mapping: Mapping, transactions: readonly Transaction[]) {
  const metadata = tr.doc.attrs.metadata
  const definitions: DocumentExport[] | undefined = metadata?.exports
  if (!definitions?.length || !before.attrs.metadata?.exports || transactions.some(isHistoryTransaction)) return
  const original: DocumentExport[] = before.attrs.metadata.exports
  const previousTargets = new Map(original.map(item => [item.id, item.target]))
  const keys = new Set(definitions.flatMap(({ target }) => target.kind === 'range' ? [target.parent] : []))
  if (!keys.size) return
  const oldParents = parents(before, keys), newParents = parents(tr.doc, keys)
  let previous: EditableBody | undefined, current: EditableBody | undefined

  function mapped(target: RangeTarget): RangeTarget | undefined {
    const old = oldParents.get(target.parent), next = newParents.get(target.parent)
    // Table commands rebuild the enclosing table but reuse intact cell contents.
    if (old && next && old.node.content === next.node.content &&
        (old.node === next.node || transactions.some(t => t.getMeta('ssdfTableEdit')))) return target
    const offsets = old && rangeOffsets(previous ??= docToBody(before), target)
    if (!offsets) {
      // A broken draft must never silently reconnect after typing or a paste.
      return next && rangeOffsets(current ??= docToBody(tr.doc), target) ? undefined : target
    }
    if (!next) return
    const coords = coordinates(old.node)
    const left = coords.editor(offsets.from, true), right = coords.editor(offsets.to, false)
    if (left === undefined || right === undefined) return
    // Bind each end to its selected side. Insertions outside either end are
    // excluded. Deleting either side (even replacing it with identical text)
    // or moving an endpoint out of its parent requires explicit reselection.
    const from = mapping.mapResult(old.start + left, 1), to = mapping.mapResult(old.start + right, -1)
    if (from.deleted || to.deleted || from.pos >= to.pos ||
        from.pos < next.start || to.pos > next.start + next.node.content.size) return
    return targetBetween(current ??= docToBody(tr.doc), next.node, from.pos - next.start, to.pos - next.start)
  }

  const exports = definitions.map(item => {
    const { target } = item
    if (target.kind !== 'range' || target !== previousTargets.get(item.id)) return item
    const next = mapped(target)
    if (next && sameRange(next, target)) return item
    // A dangling, syntactically valid leaf key survives draft validation.
    // Keeping the old offsets alone could silently select replacement text.
    return { ...item, target: next ?? { ...target, start: { ...target.start, key: newKey() } } }
  })
  if (exports.some((item, i) => item !== definitions[i])) tr.setDocAttribute('metadata', { ...metadata, exports })
}
