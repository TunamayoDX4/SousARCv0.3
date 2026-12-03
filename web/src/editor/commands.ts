import { Fragment, type Mark, type Node as PMNode, type ResolvedPos } from 'prosemirror-model'
import { toggleMark, wrapIn } from 'prosemirror-commands'
import { liftListItem, wrapInList } from 'prosemirror-schema-list'
import { NodeSelection, Selection, TextSelection, type Command, type EditorState } from 'prosemirror-state'
import { liftTarget } from 'prosemirror-transform'
import { newKey, schema } from './schema.ts'
import { makeTable, tableParts } from './adapter.ts'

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
    if (!list) return wrapInList(type)(state, dispatch)
    if (type === list.node.type) return liftListItem(n.list_item)(state, dispatch)
    dispatch?.(state.tr.setNodeMarkup(list.pos, type, list.node.attrs))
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
  if (state.selection instanceof NodeSelection) {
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
      tr.setSelection(Selection.near(tr.doc.resolve(at.from + 1), 1))
      dispatch(tr.scrollIntoView())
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

const blankRow = (count: number) => n.table_row.create(null, Array.from({ length: count }, () => n.table_cell.create()))
export const insertTable = insertBlock(makeTable(null, null, [blankRow(2), blankRow(2)]))
export const insertCode = insertBlock(n.code_block.create())

export function selectedTable(state: EditorState) {
  const { $from } = state.selection
  const table = state.selection instanceof NodeSelection && state.selection.node.type === n.table
    ? { node: state.selection.node, pos: $from.pos } : ancestor($from, 'table')
  if (!table || state.selection.to > table.pos + table.node.nodeSize) return null
  const { caption, rows } = tableParts(table.node)
  const rowNode = ancestor($from, 'table_row')
  const row = rowNode ? rows.indexOf(rowNode.node) : 0
  const col = rowNode ? $from.index(rowNode.depth) : 0
  return { ...table, caption, rows, row, col }
}

type TableAction = 'row-add' | 'row-remove' | 'col-add' | 'col-remove' | 'cell-header' | 'row-header' | 'col-header' | 'caption' | 'caption-remove'

export function tableCommand(action: TableAction): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    if (!table) return false
    let { caption, rows, row, col } = table
    const current = rows[row]
    if ((action === 'row-remove' || action === 'row-header') && !current) return false
    if ((action === 'cell-header' || action === 'col-header' || action === 'col-remove') && !current?.maybeChild(col)) return false
    if (action === 'caption-remove' && !caption) return false
    if (!dispatch) return true
    if (action === 'caption') caption ??= n.caption.create()
    if (action === 'caption-remove') caption = null
    if (action === 'row-add') {
      row = current ? row + 1 : 0
      const next = current?.children.some(cell => cell.type === n.table_cell)
        ? n.table_row.create(null, current.children.map(cell => cell.type.create()))
        : blankRow(Math.max(1, current?.childCount ?? 0))
      rows.splice(row, 0, next)
    }
    if (action === 'row-remove') rows.splice(row, 1)
    if (action === 'col-add' || action === 'col-remove') {
      if (!rows.length) rows.push(blankRow(0))
      const column = action === 'col-add' && current?.childCount ? col + 1 : col
      rows = rows.map(source => {
        const cells = [...source.children]
        if (action === 'col-remove') cells.splice(column, 1)
        else {
          const headerRow = source.childCount > 0 && cells.every(cell => cell.type === n.table_header)
          cells.splice(column, 0, (headerRow ? n.table_header : n.table_cell).create())
        }
        return n.table_row.create(source.attrs, cells)
      })
      col = column
    }
    if (action.endsWith('header')) {
      const header = action === 'row-header' ? !current.children.every(cell => cell.type === n.table_header)
        : action === 'col-header' ? rows.some(source => source.maybeChild(col)?.type === n.table_cell)
        : current.child(col).type === n.table_cell
      rows = rows.map((source, r) => n.table_row.create(source.attrs, source.children.map((cell, c) => {
        const matches = action === 'row-header' ? r === row : action === 'col-header' ? c === col : r === row && c === col
        return matches ? (header ? n.table_header : n.table_cell).create(cell.attrs, cell.content) : cell
      })))
    }
    const updated = makeTable(table.node.attrs.anchor, caption, rows)
    const tr = state.tr.replaceWith(table.pos, table.pos + table.node.nodeSize, updated)
    let target = table.pos + 1
    if (action !== 'caption') {
      row = Math.min(row, rows.length - 1)
      let index = 0
      updated.descendants((child, offset) => {
        if (child.type !== n.table_row) return
        if (index++ === row) {
          target = table.pos + offset + 2
          child.forEach((_cell, cellOffset, i) => {
            if (i === Math.min(col, child.childCount - 1)) target = table.pos + offset + cellOffset + 3
          })
        }
        return false
      })
    } else target++
    const $target = tr.doc.resolve(target)
    tr.setSelection($target.parent.inlineContent ? TextSelection.create(tr.doc, target) : NodeSelection.create(tr.doc, table.pos))
    dispatch(tr.scrollIntoView())
    return true
  }
}

// Let Tab reach the next control at either edge of the table.
export function nextCell(direction: -1 | 1): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    const cell = ancestor(state.selection.$from, 'table_cell', 'table_header')
    if (!table || !cell) return false
    const positions: number[] = []
    table.node.descendants((node, pos) => {
      if (node.type === n.table_cell || node.type === n.table_header) {
        positions.push(table.pos + 1 + pos)
        return false
      }
    })
    const next = positions[positions.indexOf(cell.pos) + direction]
    if (next === undefined) return false
    dispatch?.(state.tr.setSelection(TextSelection.create(state.doc, next + 1)).scrollIntoView())
    return true
  }
}
