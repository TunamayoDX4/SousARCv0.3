import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, TextSelection } from 'prosemirror-state'
import { schema, unmarkedInline } from './schema.ts'

const n = schema.nodes

export function blankCell(key: string | null = null) {
  return n.table_cell.create({ key })
}

export function cellHasContent(cell: PMNode) {
  return cell.content.size > 0
}

/** The cell position is immediately before the cell node. */
export function cellStartSelection(doc: PMNode, cellPos: number) {
  const cell = doc.nodeAt(cellPos)!
  return cell.type === n.function_cell || (cell.firstChild && unmarkedInline(cell.firstChild))
    ? NodeSelection.create(doc, cellPos + 1)
    : TextSelection.create(doc, cellPos + 1)
}
