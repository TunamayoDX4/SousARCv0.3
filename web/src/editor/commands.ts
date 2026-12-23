import { Fragment, type Mark, type Node as PMNode, type ResolvedPos } from 'prosemirror-model'
import { GapCursor } from 'prosemirror-gapcursor'
import { closeHistory } from 'prosemirror-history'
import { afterBlock } from './blockPosition.ts'
import { toggleMark, wrapIn } from 'prosemirror-commands'
import { liftListItem, wrapInList } from 'prosemirror-schema-list'
import { NodeSelection, Selection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import { liftTarget } from 'prosemirror-transform'
import { newKey, schema, unmarkedInline } from './schema.ts'
import { blankRow, makeTable } from './tableModel.ts'
import { tableRange, TableRangeSelection } from './tableSelection.ts'
import { markRanges, type MarkRange } from './markRanges.ts'
export { selectedTable } from './tableModel.ts'
export { confirmTableMerge, mergeTableCells, nextCell, setTableHeader, splitTableCell, tableCommand } from './tableCommands.ts'

const n = schema.nodes
const m = schema.marks
type InlineMark = 'strong' | 'emphasis' | 'italic' | 'small' | 'strike' | 'code'

function ancestor($pos: ResolvedPos, ...types: string[]) {
  for (let depth = $pos.depth; depth > 0; depth--) {
    const node = $pos.node(depth)
    if (types.includes(node.type.name)) return { node, pos: $pos.before(depth), depth }
  }
  return undefined
}

export function markActive(state: EditorState, name: InlineMark | 'link') {
  const { selection } = state
  const mark = m[name]
  if (selection.empty) return !!mark.isInSet(state.storedMarks ?? selection.$from.marks())
  return markRanges(selection, mark).some(({ nodes }) => nodes.some(node => mark.isInSet(node.marks)))
}

export function inlineCommand(name: InlineMark): Command {
  const type = m[name], toggle = toggleMark(type)
  return (state, dispatch) => {
    const { selection } = state
    if (selection.empty) return toggle(state, dispatch)
    const ranges = markRanges(selection, type)
    if (!ranges.length) return false
    const rectangle = tableRange(selection)
    // Keep the native toggle semantics for text ranges without unmarked atoms.
    if (!rectangle && !state.doc.slice(selection.from, selection.to).content.content.some(hasUnmarkedInline)) {
      return toggle(state, dispatch)
    }
    if (dispatch) {
      const remove = ranges.some(({ nodes }) => nodes.some(node => type.isInSet(node.marks)))
      const tr = state.tr
      for (const { from, to } of ranges) {
        if (remove) tr.removeMark(from, to, type)
        else tr.addMark(from, to, type.create())
      }
      if (tr.docChanged) dispatch(tr.scrollIntoView())
    }
    return true
  }
}

function hasUnmarkedInline(node: PMNode): boolean {
  return unmarkedInline(node) || node.children.some(hasUnmarkedInline)
}

export function listCommand(ordered: boolean): Command {
  const type = ordered ? n.ordered_list : n.bullet_list
  return (state, dispatch) => {
    const list = ancestor(state.selection.$from, 'ordered_list', 'bullet_list')
    const apply: typeof dispatch = dispatch && (tr => dispatch(closeHistory(tr)))
    if (!list) return wrapInList(type)(state, apply)
    if (type === list.node.type) return liftListItem(n.list_item)(state, apply)
    apply?.(state.tr.setNodeMarkup(list.pos, type, list.node.attrs))
    return true
  }
}

export const quoteCommand: Command = (state, dispatch) => {
  const { $from, $to } = state.selection
  const quote = ancestor($from, 'quote')
  if (!quote) return wrapIn(n.quote)(state, dispatch)
  const range = $from.blockRange($to, node => node === quote.node)
  const target = range && liftTarget(range)
  if (!range || target == null) return false
  dispatch?.(state.tr.lift(range, target).scrollIntoView())
  return true
}

export function insertionPoint(state: EditorState) {
  const { $from } = state.selection
  const table = ancestor($from, 'table')
  if (table) return { from: table.pos + table.node.nodeSize, to: table.pos + table.node.nodeSize }
  if (state.selection instanceof GapCursor || state.selection instanceof NodeSelection) {
    const to = state.selection.to
    return { from: to, to }
  }
  if (!$from.parent.isTextblock) return null
  const to = $from.after()
  return { from: $from.parent.type === n.paragraph && !$from.parent.content.size ? $from.before() : to, to }
}

export function insertBlock(node: PMNode): Command {
  return (state, dispatch) => {
    const at = insertionPoint(state)
    if (!at) return false
    const $pos = state.doc.resolve(at.from)
    if (!$pos.parent.canReplace($pos.index(), state.doc.resolve(at.to).index(), Fragment.from(node))) return false
    if (dispatch) {
      const tr = state.tr.replaceWith(at.from, at.to, node)
      const next = node.type === n.horizontal_rule || node.type === n.image
        ? afterBlock(tr.doc, at.from + node.nodeSize)
        : Selection.near(tr.doc.resolve(at.from + 1), 1)
      if (next) tr.setSelection(next)
      dispatch(closeHistory(tr).scrollIntoView())
    }
    return true
  }
}

export const paragraphCommand: Command = (state, dispatch) => {
  const { $from } = state.selection
  if ($from.parent.type === n.heading) {
    const section = $from.node(-1)
    const title = n.paragraph.create({ key: section.attrs.anchor }, $from.parent.content)
    const start = $from.before(-1)
    if (dispatch) {
      const tr = state.tr.replaceWith(start, $from.after(-1), [title, ...section.children.slice(1)])
      dispatch(tr.setSelection(TextSelection.create(tr.doc, start + 1 + $from.parentOffset)).scrollIntoView())
    }
    return true
  }
  return insertBlock(n.paragraph.create())(state, dispatch)
}

export function headingCommand(level: number): Command {
  return (state, dispatch) => {
    const { $from } = state.selection
    if (ancestor($from, 'table_cell', 'table_header', 'function_cell')) return false
    const parent = $from.parent
    if (parent.type === n.heading) {
      dispatch?.(state.tr.setNodeAttribute($from.before(), 'level', level))
      return true
    }
    const replace = parent.type === n.paragraph
    if (replace && hasUnmarkedInline(parent)) return false
    const heading = n.heading.create({ level }, replace && parent.textContent ? schema.text(parent.textContent) : null)
    const section = n.section.create({ anchor: replace ? parent.attrs.key : null }, heading)
    if (!replace) return insertBlock(section)(state, dispatch)
    if (dispatch) {
      const start = $from.before()
      const tr = state.tr.replaceWith(start, $from.after(), section)
      dispatch(tr.setSelection(TextSelection.create(tr.doc, start + 2 + Math.min($from.parentOffset, heading.content.size))).scrollIntoView())
    }
    return true
  }
}

export function selectedLink(state: EditorState): { mark: Mark; from: number; to: number } | null {
  const { selection } = state
  if (!(selection instanceof TextSelection)) return null
  return linkAt(selection.$from)
}

export function linkAt($from: ResolvedPos) {
  const nearby = [$from.nodeAfter, $from.nodeBefore]
  const mark = nearby.map(node => node && m.link.isInSet(node.marks)).find(value => value)
  if (!mark || !$from.parent.inlineContent) return null
  let from = $from.pos, to = from
  while (from > $from.start()) {
    const before = $from.doc.resolve(from).nodeBefore
    if (!before || !mark.isInSet(before.marks)) break
    from -= before.nodeSize
  }
  while (to < $from.end()) {
    const after = $from.doc.resolve(to).nodeAfter
    if (!after || !mark.isInSet(after.marks)) break
    to += after.nodeSize
  }
  return { mark, from, to }
}

function linkRanges(selection: Selection) {
  if (!(selection instanceof TextSelection || selection instanceof TableRangeSelection)) return []
  return markRanges(selection, m.link).filter(({ nodes }) => nodes.some(node => node.type !== n.empty_inline))
}

function linkMarks(node: PMNode) {
  return node.marks.filter(mark => mark.type === m.link)
}

export function linkSelectionState(state: EditorState) {
  const { selection } = state
  if (selection.empty) {
    const existing = selectedLink(state)
    const href: string | undefined = existing?.mark.attrs.href
    return { href: href ?? null, mixed: false,
      canApply: selection instanceof TextSelection && selection.$from.parent.type.allowsMarkType(m.link), canRemove: !!existing }
  }

  const cells = linkRanges(selection)
  const hrefs = new Set<string | null>()
  let canRemove = false
  for (const { nodes } of cells) {
    for (const node of nodes) {
      const links = linkMarks(node)
      canRemove ||= links.length > 0
      if (node.type === n.empty_inline) continue
      if (links.length === 0) hrefs.add(null)
      for (const link of links) hrefs.add(link.attrs.href)
    }
  }
  return { href: hrefs.size === 1 ? hrefs.values().next().value ?? null : null,
    mixed: hrefs.size > 1, canApply: cells.length > 0 &&
      (!!tableRange(selection) || selection.$from.parent.type.allowsMarkType(m.link)), canRemove }
}

function editRangeLinks(state: EditorState, cells: MarkRange[], href: string | null,
  dispatch?: (tr: Transaction) => void) {
  if (!cells.length || (href === null && !cells.some(({ nodes }) => nodes.some(node => m.link.isInSet(node.marks))))) return false
  if (!dispatch) return true

  const tr = state.tr
  for (const { from, to, nodes } of cells) {
    if (href === null) {
      tr.removeMark(from, to, m.link)
      continue
    }
    const links = nodes.map(linkMarks)
    const existing = links.find(marks => marks.length)?.[0]
    const whole = existing && links.every(marks => marks.length === 1 && existing.eq(marks[0]))
    if (whole && existing.attrs.href === href) continue
    tr.removeMark(from, to, m.link)
    // A link spanning a run goes outside its existing wrappers to preserve their SSDF keys and spans.
    tr.addMark(from, to, m.link.create({ href, key: existing?.attrs.key ?? newKey(), depth: whole ? existing.attrs.depth : -1 }))
  }
  if (tr.docChanged) dispatch(closeHistory(tr).scrollIntoView())
  return true
}

export function canInsertLinkLabel(selection: Selection) {
  if (!selection.empty) return false
  const { $from } = selection
  if (selection instanceof GapCursor) return $from.parent.canReplaceWith($from.index(), $from.index(), n.paragraph)
  return selection instanceof TextSelection && $from.parent.type.allowsMarkType(m.link)
}

export function insertLinkLabel(state: EditorState, label: string, href: string | null) {
  const marks = (state.storedMarks ?? state.selection.$from.marks())
    .filter(mark => mark.type !== m.link && mark.type !== m.text_key)
  if (href !== null) marks.push(m.link.create({ href, key: newKey() }))
  const text = schema.text(label, marks)
  const node = state.selection instanceof GapCursor ? n.paragraph.create(null, text) : text
  return state.tr.replaceSelectionWith(node, false)
}

export function linkCommand(href: string | null, label?: string): Command {
  return (state, dispatch) => {
    const { selection } = state
    const rectangle = tableRange(selection)
    if (rectangle) return editRangeLinks(state, linkRanges(rectangle), href, dispatch)
    // An explicit label gives cursor paste its own link inside or beside an existing one.
    if (selection.empty && href !== null && label !== undefined) {
      if (!canInsertLinkLabel(selection)) return false
      dispatch?.(insertLinkLabel(state, label || href, href).scrollIntoView())
      return true
    }
    if (!(selection instanceof TextSelection) || !selection.$from.parent.type.allowsMarkType(m.link)) return false
    if (!selection.empty) {
      const ranges = linkRanges(selection)
      if (!ranges.length) return false
      if (state.doc.slice(selection.from, selection.to).content.content.some(hasUnmarkedInline)) {
        return editRangeLinks(state, ranges, href, dispatch)
      }
    }
    const existing = selectedLink(state)
    let { from, to } = selection
    // Editing within a link changes its target across all nested styling.
    const whole = existing && (selection.empty || (from === existing.from && to === existing.to))
    if (whole) ({ from, to } = existing)
    if (href === null && !existing && selection.empty) return false
    if (dispatch) {
      if (from === to && href !== null) {
        dispatch(insertLinkLabel(state, href, href).scrollIntoView())
      } else {
        const tr = state.tr
        tr.removeMark(from, to, whole && label === undefined ? existing.mark : m.link)
        if (href !== null) tr.addMark(from, to, m.link.create({ ...(whole ? existing.mark.attrs : {}), href }))
        dispatch(tr.scrollIntoView())
      }
    }
    return true
  }
}

export const insertTable = insertBlock(makeTable(null, 'first_row', null, [blankRow(2), blankRow(2)]))
export const insertCode = insertBlock(n.code_block.create())
export const insertRule = insertBlock(n.horizontal_rule.create())
