import { GapCursor } from 'prosemirror-gapcursor'
import type { Node as PMNode } from 'prosemirror-model'
import { TextSelection } from 'prosemirror-state'
import { schema } from './schema.ts'

/** A caret at a block boundary, without editing the document just to move there. */
export function afterBlock(doc: PMNode, pos: number) {
  const $pos = doc.resolve(pos)
  return $pos.nodeAfter?.type === schema.nodes.paragraph
    ? TextSelection.create(doc, pos + 1) : new GapCursor($pos)
}
