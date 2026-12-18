import { Fragment, Slice, type Node as PMNode } from 'prosemirror-model'
import { isCell, makeTable, tableIndex } from './tableModel.ts'
import { schema } from './schema.ts'

const n = schema.nodes

// Keep rejection distinct from an ordinary empty paste. Replacing a selection with
// an empty slice would delete its contents even though the table was rejected.
export const rejectedTableSlice = new Slice(Fragment.empty, 0, 0)

function normalizeTable(node: PMNode) {
  for (const child of node.children) {
    if (child === node.firstChild && child.type === n.caption) continue
    if ((child.type !== n.table_body && child.type !== n.table_head) ||
        !child.children.every(row => row.type === n.table_row && row.children.every(isCell))) {
      throw new RangeError('Incomplete table in clipboard')
    }
  }
  const { owners, caption, rows } = tableIndex(node)
  let position = node.attrs.headerPosition
  if (position == null) {
    const anyHeader = owners.some(slot => slot.cell.type === n.table_header)
    const exactColumn = owners.every(s => (s.col === 0) === (s.cell.type === n.table_header))
    const exactRow = owners.every(s => (s.row === 0) === (s.cell.type === n.table_header))
    position = !anyHeader ? 'none' : exactColumn && !exactRow ? 'first_column' : 'first_row'
  }
  const normalized = makeTable(node.attrs.anchor, position, caption, rows, node.attrs)
  normalized.check()
  return normalized.eq(node) ? node : normalized
}

export function normalizeTableSlice(slice: Slice): Slice {
  // An ordinary text selection inside a cell can carry open table/row wrappers
  // from ProseMirror's clipboard context. Only its inline fragment was copied.
  let path = slice.content
  if (slice.openStart === slice.openEnd) {
    for (let depth = 1; depth <= slice.openStart && path.childCount === 1; depth++) {
      const child = path.firstChild!
      if (isCell(child) || child.type === n.caption) {
        const remaining = slice.openStart - depth
        return new Slice(child.content, remaining, remaining)
      }
      path = child.content
    }
  }
  function visit(node: PMNode, openStart: number, openEnd: number): PMNode {
    if (node.type === n.table) {
      if (openStart > 0 || openEnd > 0) throw new RangeError('Partial clipboard table')
      return normalizeTable(node)
    }
    if (isCell(node) || [n.table_head, n.table_body, n.table_row, n.caption].includes(node.type)) {
      throw new RangeError('Clipboard fragment has no table')
    }
    if (node.isTextblock || node.isLeaf) return node
    return node.copy(normalize(node.content, openStart - 1, openEnd - 1))
  }
  function normalize(fragment: Fragment, openStart: number, openEnd: number) {
    let result = fragment
    fragment.forEach((child, _offset, i) => {
      const node = visit(child, i === 0 ? openStart : 0, i === fragment.childCount - 1 ? openEnd : 0)
      if (node !== child) result = result.replaceChild(i, node)
    })
    return result
  }
  try {
    const content = normalize(slice.content, slice.openStart, slice.openEnd)
    return content === slice.content ? slice : new Slice(content, slice.openStart, slice.openEnd)
  } catch (error) {
    if (error instanceof RangeError) return rejectedTableSlice
    throw error
  }
}
