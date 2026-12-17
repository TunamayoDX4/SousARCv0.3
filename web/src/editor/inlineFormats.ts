import { DOMSerializer, type Mark, type MarkType, type Node as PMNode, type ResolvedPos } from 'prosemirror-model'
import { closeHistory } from 'prosemirror-history'
import { Plugin, TextSelection, type Command, type EditorState } from 'prosemirror-state'
import { validLabel, type ColorName } from './formatTypes.ts'
import { formatSpecs, hexColor } from './inlineSpecs.ts'
import { rubyLineBoundary } from './rubyIdentity.ts'
import { newKey, schema, wrappers } from './schema.ts'
import { isCell } from './tableModel.ts'
import { TableRangeSelection } from './tableSelection.ts'

export { formatSpecs } from './inlineSpecs.ts'

export const inlineFormatPlugin = new Plugin({
  props: {
    markViews: {
      ruby(mark, view) {
        const { dom, contentDOM } = DOMSerializer.renderSpec(view.dom.ownerDocument, formatSpecs.ruby.toDOM(mark))
        const reading = dom.lastChild as HTMLElement
        return { dom, contentDOM, ignoreMutation: mutation => mutation.type !== 'selection' && reading.contains(mutation.target) }
      },
    },
  },
})

type Range = { from: number; to: number }

function markRange($pos: ResolvedPos, mark: Mark): Range {
  let from = $pos.pos, to = from
  while (from > $pos.start()) {
    const node = $pos.doc.resolve(from).nodeBefore
    if (!node || !mark.isInSet(node.marks)) break
    from -= node.nodeSize
  }
  while (to < $pos.end()) {
    const node = $pos.doc.resolve(to).nodeAfter
    if (!node || !mark.isInSet(node.marks)) break
    to += node.nodeSize
  }
  return { from, to }
}

function wrapperInsertionDepth(doc: PMNode, { from, to }: Range, exclude: MarkType) {
  let prefix: Mark[] | undefined
  doc.nodesBetween(from, to, node => {
    if (!node.isInline) return
    const path = wrappers(node.marks).filter(mark => mark.type !== exclude)
    prefix ??= path
    let shared = 0
    while (shared < prefix.length && shared < path.length && prefix[shared].eq(path[shared])) shared++
    prefix = prefix.slice(0, shared)
  })
  // Insert after the shared ancestors and before any existing child wrappers.
  return (prefix?.at(-1)?.attrs.depth ?? -1) + 0.5
}

function rubyTarget(state: EditorState) {
  const { selection, doc } = state
  const { $from, $to } = selection
  if (!(selection instanceof TextSelection) || !$from.sameParent($to) ||
      ($from.parent.type !== schema.nodes.paragraph && !isCell($from.parent))) return null
  const type = schema.marks.ruby
  if (!type) return null

  let { from, to } = selection
  let existing: Mark | undefined
  const near = [$from.nodeAfter, $from.nodeBefore]
  for (const node of near) {
    const ruby = node && type.isInSet(node.marks)
    if (!ruby) continue
    const range = markRange($from, ruby)
    if (range.to < to) continue
    from = range.from
    to = range.to
    existing = ruby
    break
  }
  // A partial overlap would split an existing reading across unrelated bases.
  if (!existing) {
    for (const edge of [$from, $to]) {
      const mark = edge.nodeBefore && type.isInSet(edge.nodeBefore.marks)
      if (mark && edge.nodeAfter && mark.isInSet(edge.nodeAfter.marks)) return null
    }
  }
  if (from === to || doc.slice(from, to).content.content.some(rubyLineBoundary)) return null
  const base = doc.textBetween(from, to)
  return base.length ? { from, to, base, existing } : null
}

export function rubySelection(state: EditorState): { base: string; reading: string | null } | null {
  const target = rubyTarget(state)
  return target && { base: target.base, reading: target.existing?.attrs.reading ?? null }
}

export function applyRuby(reading: string | null): Command {
  return (state, dispatch) => {
    if (reading !== null && !validLabel(reading)) return false
    const target = rubyTarget(state)
    if (!target) return false
    const { from, to, existing } = target
    const type = schema.marks.ruby
    if (reading === null && !state.doc.rangeHasMark(from, to, type)) return false
    if (!dispatch || existing?.attrs.reading === reading) return true
    const tr = state.tr.removeMark(from, to, type)
    if (reading !== null) {
      const attrs = existing?.attrs ?? { key: newKey(), depth: wrapperInsertionDepth(tr.doc, target, type) }
      tr.addMark(from, to, type.create({ ...attrs, reading }))
    }
    if (tr.docChanged) dispatch(closeHistory(tr).scrollIntoView())
    return true
  }
}

function colorRanges(state: EditorState, type: MarkType): Range[] {
  const { doc, selection } = state
  // A table rectangle exposes each selected owner as its own selection range.
  const rectangle = selection instanceof TableRangeSelection ? selection :
    TableRangeSelection.between(selection.$anchor, selection.$head)
  const ranges = rectangle?.ranges ?? (selection instanceof TextSelection ? selection.ranges : [])
  const result: Range[] = []
  for (const { $from, $to } of ranges) {
    if ($from.pos === $to.pos) continue
    doc.nodesBetween($from.pos, $to.pos, (node, at) => {
      if (!node.isTextblock) return
      if (!node.type.allowsMarkType(type)) return false
      const from = Math.max(at + 1, $from.pos), to = Math.min(at + node.nodeSize - 1, $to.pos)
      if (from < to && node.textBetween(from - at - 1, to - at - 1, '', () => '')) result.push({ from, to })
      return false
    })
  }
  return result
}

export function colorSelection(state: EditorState, name: ColorName): string | null | 'mixed' | undefined {
  const type = schema.marks[name]
  if (!type) return undefined
  if (state.selection.empty) {
    const cursor = state.selection instanceof TextSelection && state.selection.$cursor
    if (!cursor || !cursor.parent.type.allowsMarkType(type)) return undefined
    return type.isInSet(state.storedMarks ?? cursor.marks())?.attrs.color ?? null
  }
  const ranges = colorRanges(state, type)
  const colors = new Set<string | null>()
  for (const { from, to } of ranges) {
    if (from === to) continue
    state.doc.nodesBetween(from, to, node => {
      if (node.isText) colors.add(type.isInSet(node.marks)?.attrs.color ?? null)
    })
    if (colors.size > 1) return 'mixed'
  }
  return colors.values().next().value
}

export function applyColor(name: ColorName, color: string | null): Command {
  return (state, dispatch) => {
    const type = schema.marks[name]
    if (!type || (color !== null && !hexColor.test(color))) return false
    if (state.selection.empty) {
      const current = colorSelection(state, name)
      if (current === undefined) return false
      if (dispatch && current !== color) {
        const tr = closeHistory(state.tr)
        dispatch(color === null ? tr.removeStoredMark(type) : tr.addStoredMark(type.create({ key: newKey(), color })))
      }
      return true
    }
    const ranges = colorRanges(state, type)
    if (!ranges.length || (color === null && !ranges.some(({ from, to }) => state.doc.rangeHasMark(from, to, type)))) return false
    if (!dispatch || (color !== null && color === colorSelection(state, name))) return true

    const tr = state.tr
    for (const range of ranges) {
      const { from, to } = range
      const at = state.doc.resolve(from)
      const existing = at.nodeAfter && type.isInSet(at.nodeAfter.marks)
      const oldRange = existing && markRange(at, existing)
      const whole = oldRange && oldRange.from === from && oldRange.to === to
      tr.removeMark(from, to, type)
      if (color !== null) {
        const attrs = whole && existing ? existing.attrs : { key: newKey(), depth: wrapperInsertionDepth(tr.doc, range, type) }
        tr.addMark(from, to, type.create({ ...attrs, color }))
      }
    }
    if (tr.docChanged) dispatch(closeHistory(tr).scrollIntoView())
    return true
  }
}
