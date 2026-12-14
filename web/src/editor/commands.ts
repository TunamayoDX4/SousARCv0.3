import { Fragment, type Mark, type Node as PMNode, type ResolvedPos } from 'prosemirror-model'
import { GapCursor } from 'prosemirror-gapcursor'
import { closeHistory } from 'prosemirror-history'
import { afterBlock } from './blockPosition.ts'
import { toggleMark, wrapIn } from 'prosemirror-commands'
import { liftListItem, wrapInList } from 'prosemirror-schema-list'
import { NodeSelection, Selection, TextSelection, type Command, type EditorState } from 'prosemirror-state'
import { liftTarget } from 'prosemirror-transform'
import { newKey, schema } from './schema.ts'
import { blankRow, makeTable } from './tableModel.ts'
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
}

export function markActive(state: EditorState, name: InlineMark | 'link') {
  const { empty, $from, from, to } = state.selection
  return empty ? !!m[name].isInSet(state.storedMarks ?? $from.marks()) : state.doc.rangeHasMark(from, to, m[name])
}

export function inlineCommand(name: InlineMark) {
  return toggleMark(m[name])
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

function insertionPoint(state: EditorState) {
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
      const next = node.type === n.horizontal_rule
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
    const parent = $from.parent
    if (parent.type === n.heading) {
      dispatch?.(state.tr.setNodeAttribute($from.before(), 'level', level))
      return true
    }
    const replace = parent.type === n.paragraph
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
  const { $from } = state.selection
  const nearby = [$from.nodeAfter, $from.nodeBefore]
  const mark = nearby.map(node => node && m.link.isInSet(node.marks)).find(value => value)
  if (!mark || !$from.parent.inlineContent) return null
  let from = $from.pos, to = from
  while (from > $from.start()) {
    const before = state.doc.resolve(from).nodeBefore
    if (!before || !mark.isInSet(before.marks)) break
    from -= before.nodeSize
  }
  while (to < $from.end()) {
    const after = state.doc.resolve(to).nodeAfter
    if (!after || !mark.isInSet(after.marks)) break
    to += after.nodeSize
  }
  return { mark, from, to }
}

export function linkCommand(href: string | null): Command {
  return (state, dispatch) => {
    const { selection } = state
    if (!selection.$from.parent.type.allowsMarkType(m.link)) return false
    const existing = selectedLink(state)
    let { from, to } = selection
    // Editing within a link changes its target across all nested styling.
    const whole = existing && (selection.empty || (from === existing.from && to === existing.to))
    if (whole) ({ from, to } = existing)
    if (href === null && !existing && selection.empty) return false
    if (dispatch) {
      const tr = state.tr
      if (from === to && href !== null) {
        const marks = state.storedMarks ?? selection.$from.marks()
        tr.replaceSelectionWith(schema.text(href, [...marks.filter(mark => mark.type !== m.link && mark.type !== m.text_key),
          m.link.create({ href, key: newKey() })]), false)
      } else {
        tr.removeMark(from, to, whole ? existing.mark : m.link)
        if (href !== null) tr.addMark(from, to, m.link.create({ ...(whole ? existing.mark.attrs : {}), href }))
      }
      dispatch(tr.scrollIntoView())
    }
    return true
  }
}

export const insertTable = insertBlock(makeTable(null, 'first_row', null, [blankRow(2), blankRow(2)]))
export const insertCode = insertBlock(n.code_block.create())
export const insertRule = insertBlock(n.horizontal_rule.create())
