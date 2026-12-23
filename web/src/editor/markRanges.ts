import type { MarkType, Node as PMNode } from 'prosemirror-model'
import type { Selection } from 'prosemirror-state'
import { unmarkedInline } from './schema.ts'
import { tableRange } from './tableSelection.ts'

export type MarkRange = { from: number; to: number; nodes: PMNode[] }

// Text wrappers must stop at an inline image or reference.
function inlineRanges(parent: PMNode, start: number, from: number, to: number, result: MarkRange[]) {
  let run: MarkRange | undefined
  parent.nodesBetween(from - start, to - start, (node, offset) => {
    if (unmarkedInline(node)) {
      run = undefined
      return false
    }
    const left = Math.max(start + offset, from), right = Math.min(start + offset + node.nodeSize, to)
    if (!run) {
      run = { from: left, to: right, nodes: [] }
      result.push(run)
    }
    run.to = right
    run.nodes.push(node)
    return false
  })
}

export function markRanges(selection: Selection, type: MarkType): MarkRange[] {
  const rectangle = tableRange(selection)
  const result: MarkRange[] = []
  for (const { $from, $to } of rectangle?.ranges ?? selection.ranges) {
    if ($from.pos === $to.pos) continue
    // Rectangles give us each owner directly, even when its span intersects
    // the rectangle more than once. Avoid rescanning the table for each cell.
    if ($from.sameParent($to) && $from.parent.isTextblock) {
      if ($from.parent.type.allowsMarkType(type)) inlineRanges($from.parent, $from.start(), $from.pos, $to.pos, result)
      continue
    }
    $from.doc.nodesBetween($from.pos, $to.pos, (parent, at) => {
      if (!parent.isTextblock) return
      if (parent.type.allowsMarkType(type)) {
        const start = at + 1
        inlineRanges(parent, start, Math.max(start, $from.pos), Math.min(start + parent.content.size, $to.pos), result)
      }
      return false
    })
  }
  return result
}
