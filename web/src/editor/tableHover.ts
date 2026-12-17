import type { Node as PMNode } from 'prosemirror-model'
import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet, type EditorView } from 'prosemirror-view'
import { cellAtPosition, tableIndex } from './tableModel.ts'

interface Hover {
  cellPos: number
  decorations: DecorationSet
}
const key = new PluginKey<Hover | null>('tableHover')

function highlight(doc: PMNode, cellPos: number): Hover | null {
  const hit = cellAtPosition(doc.resolve(cellPos + 1))
  if (!hit) return null
  const table = tableIndex(hit.node)
  const { row, col } = hit.slot
  const decorations: Decoration[] = []
  for (const slot of table.owners) {
    const inRow = slot.row <= row && row < slot.row + slot.rowspan
    const inColumn = slot.col <= col && col < slot.col + slot.colspan
    if (!inRow && !inColumn) continue
    const at = hit.pos + table.offsets.get(slot)!
    const name = slot === hit.slot ? 'table-cell-hover' : inRow ? 'table-row-hover' : 'table-column-hover'
    decorations.push(Decoration.node(at, at + slot.cell.nodeSize, { class: name }))
  }
  return { cellPos, decorations: DecorationSet.create(doc, decorations) }
}

function hover(view: EditorView, target: EventTarget | null) {
  const cell = (target as Element | null)?.closest?.('td,th')
  const pos = cell && view.dom.contains(cell) ? view.posAtDOM(cell, 0) - 1 : null
  if (pos !== (key.getState(view.state)?.cellPos ?? null)) {
    view.dispatch(view.state.tr.setMeta(key, pos).setMeta('addToHistory', false))
  }
  return false
}

export const tableHoverPlugin = new Plugin<Hover | null>({
  key,
  state: {
    init: () => null,
    apply(tr, previous) {
      const pos: number | null | undefined = tr.getMeta(key)
      if (pos !== undefined) return pos === null ? null : highlight(tr.doc, pos)
      if (!previous || !tr.docChanged) return previous
      const mapped = tr.mapping.mapResult(previous.cellPos)
      return mapped.deleted ? null : highlight(tr.doc, mapped.pos)
    },
  },
  props: {
    decorations: state => key.getState(state)?.decorations,
    handleDOMEvents: {
      pointerover: (view, event) => hover(view, event.target),
      pointerout: (view, event) => hover(view, event.relatedTarget),
      pointerleave: view => hover(view, null),
    },
  },
})
