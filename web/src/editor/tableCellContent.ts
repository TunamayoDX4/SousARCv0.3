import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, TextSelection } from 'prosemirror-state'
import { newKey, schema } from './schema.ts'

const n = schema.nodes

export function blankCell(key: string | null = null) {
  return n.table_cell.create({ key }, n.paragraph.create({ key: key ? newKey() : null }))
}

export function cellHasContent(cell: PMNode) {
  return cell.children.some(block => block.type === n.image ||
    (block.type === n.paragraph && block.content.size > 0))
}

/** The cell position is immediately before the cell node. */
export function cellStartSelection(doc: PMNode, cellPos: number) {
  const cell = doc.nodeAt(cellPos)!
  return cell.firstChild?.type === n.image
    ? NodeSelection.create(doc, cellPos + 1)
    : TextSelection.create(doc, cellPos + 2)
}
