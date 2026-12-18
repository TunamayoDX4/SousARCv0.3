import { Fragment, Slice, type Node as PMNode, type ResolvedPos } from 'prosemirror-model'
import { NodeSelection, Plugin, Selection, SelectionRange, TextSelection, type Command } from 'prosemirror-state'
import type { Mappable } from 'prosemirror-transform'
import { Decoration, DecorationSet, type EditorView } from 'prosemirror-view'
import { cellAtPosition, makeTable, selectedTable, tableIndex, type CellSlot } from './tableModel.ts'
import { schema } from './schema.ts'
import { cellStartSelection } from './tableCellContent.ts'

export function cellRectangle(owners: readonly CellSlot[], anchor: CellSlot, head: CellSlot) {
  const top = Math.min(anchor.row, head.row), left = Math.min(anchor.col, head.col)
  const bottom = Math.max(anchor.row + anchor.rowspan, head.row + head.rowspan)
  const right = Math.max(anchor.col + anchor.colspan, head.col + head.colspan)
  const cells = owners.filter(s => s.row < bottom && s.col < right && s.row + s.rowspan > top && s.col + s.colspan > left)
  const partial = cells.filter(s => s.row < top || s.col < left || s.row + s.rowspan > bottom || s.col + s.colspan > right)
  return { top, left, bottom, right, cells, partial }
}

function rectangleBetween($anchor: ResolvedPos, $head: ResolvedPos) {
  const a = cellAtPosition($anchor), b = cellAtPosition($head)
  if (!a || !b || a.pos !== b.pos || a.slot === b.slot) return null
  const table = tableIndex(a.node)
  return { table, pos: a.pos, rect: cellRectangle(table.owners, a.slot, b.slot), head: b.slot }
}

type CellArea = NonNullable<ReturnType<typeof rectangleBetween>>

// Give PM one editable range per owner so typing or cutting never joins rows across the rectangle.
export class TableRangeSelection extends Selection {
  visible = false
  // Logical owners are immutable for this document. Reuse the same set for
  // painting, hit testing and copying, and rebuild it in map() after edits.
  readonly area: CellArea

  private constructor($anchor: ResolvedPos, $head: ResolvedPos, area: CellArea) {
    const { table, pos, rect, head } = area
    const first = (slot: CellSlot) => slot === head ? 0 : 1
    const ranges = [...rect.cells].sort((a, b) => first(a) - first(b)).map(slot => {
      const start = pos + table.offsets.get(slot)! + 1
      return new SelectionRange($head.doc.resolve(start), $head.doc.resolve(start + slot.cell.content.size))
    })
    super($anchor, $head, ranges)
    this.area = area
  }

  // EditorView chooses the common DOM ancestor for anchor/head from these bounds.
  // The individual ranges below still delimit each owner's editable content.
  get $from() { return this.$anchor.min(this.$head) }
  get $to() { return this.$anchor.max(this.$head) }
  get empty() { return false }

  // Share the painted owners, including partially intersecting merged cells.
  containsCell($point: ResolvedPos) {
    if ($point.doc !== this.$anchor.doc) return false
    const hit = cellAtPosition($point)
    return !!hit && this.area.pos === hit.pos && this.area.rect.cells.includes(hit.slot)
  }

  static between($anchor: ResolvedPos, $head: ResolvedPos) {
    const area = rectangleBetween($anchor, $head)
    return area ? new TableRangeSelection($anchor, $head, area) : null
  }

  eq(other: Selection) {
    return other instanceof TableRangeSelection && this.anchor === other.anchor && this.head === other.head
  }

  map(doc: PMNode, mapping: Mappable) {
    return this.getBookmark().map(mapping).resolve(doc)
  }

  getBookmark() { return rangeBookmark(this.anchor, this.head) }
  toJSON() { return { type: 'ssdf-table-range', anchor: this.anchor, head: this.head } }
  static fromJSON(doc: PMNode, json: { anchor: number; head: number }) {
    return rangeBookmark(json.anchor, json.head).resolve(doc)
  }

  content() {
    const { table, rect } = this.area
    if (rect.partial.length) return Slice.empty
    const rows = table.rows.slice(rect.top, rect.bottom).map((row, i) =>
      schema.nodes.table_row.create(row.attrs, table.grid.byRow[i + rect.top]
        .filter(slot => slot.col >= rect.left && slot.col < rect.right).map(slot => slot.cell)))
    const position = table.headerPosition === 'first_row' && rect.top === 0 ? 'first_row' :
      table.headerPosition === 'first_column' && rect.left === 0 ? 'first_column' : 'none'
    return new Slice(Fragment.from(makeTable(null, position, null, rows)), 0, 0)
  }
}

function rangeBookmark(anchor: number, head: number) {
  return {
    map(mapping: Mappable) { return rangeBookmark(mapping.map(anchor), mapping.map(head)) },
    resolve(doc: PMNode): Selection {
      const $anchor = doc.resolve(anchor), $head = doc.resolve(head)
      return TableRangeSelection.between($anchor, $head) ??
        ($anchor.pos === $head.pos && cellAtPosition($head) ? cellPointSelection($head) : TextSelection.between($anchor, $head))
    },
  }
}
Selection.jsonID('ssdf-table-range', TableRangeSelection)

// Commands can also receive a regular text selection across two cells.
export function selectedCellArea(selection: Selection) {
  return selection instanceof TableRangeSelection ? selection.area : rectangleBetween(selection.$anchor, selection.$head)
}

export function tableRange(selection: Selection) {
  return selection instanceof TableRangeSelection ? selection : selection instanceof TextSelection && !selection.empty
    ? TableRangeSelection.between(selection.$anchor, selection.$head) : null
}

// Walk selected owners directly, including every paragraph within each cell.
export function cellParagraphRanges(selection: TableRangeSelection) {
  return selection.ranges.flatMap(({ $from }) => {
    const paragraphs: { from: number; to: number; nodes: readonly PMNode[] }[] = []
    $from.parent.forEach((block, offset) => {
      if (block.type !== schema.nodes.paragraph) return
      const from = $from.pos + offset + 1
      paragraphs.push({ from, to: from + block.content.size, nodes: block.children })
    })
    return paragraphs
  })
}

// Coordinates in cell padding can resolve between blocks. An image is
// selectable even when the cell has no textblock.
export function cellPointSelection(point: ResolvedPos): Selection {
  if (point.parent.isTextblock) return new TextSelection(point)
  if (point.nodeAfter?.type === schema.nodes.image) return NodeSelection.create(point.doc, point.pos)
  if (point.nodeBefore?.type === schema.nodes.image) return NodeSelection.create(point.doc, point.pos - point.nodeBefore.nodeSize)
  return Selection.near(point, point.nodeAfter ? 1 : -1)
}

export function extendCellRange(dr: number, dc: number): Command {
  return (state, dispatch) => {
    const table = selectedTable(state)
    if (!table?.slot || !cellAtPosition(state.selection.$anchor)) return false
    const { row, col, rowspan, colspan } = table.slot
    const next = table.grid.at(row + (dr > 0 ? rowspan : dr), col + (dc > 0 ? colspan : dc))
    if (!next) return false
    if (dispatch) {
      const head = cellStartSelection(state.doc, table.pos + table.offsets.get(next)!)
      const selection = TableRangeSelection.between(state.selection.$anchor, head.$anchor) ?? head
      dispatch(state.tr.setSelection(selection).scrollIntoView())
    }
    return true
  }
}

// A partial overlap has no rectangular table slice. Keep a failed copy/cut
// from overwriting the clipboard or removing the original cell contents.
function rejectPartialCopy(view: EditorView, event: ClipboardEvent) {
  const selection = view.state.selection
  if (!(selection instanceof TableRangeSelection) || !selection.area.rect.partial.length) return false
  event.preventDefault()
  return true
}

export const tableSelectionPlugin = new Plugin({
  props: {
    handleDOMEvents: { copy: rejectPartialCopy, cut: rejectPartialCopy },
    createSelectionBetween(_view, $anchor, $head) { return TableRangeSelection.between($anchor, $head) },
    decorations(state) {
      const selection = state.selection
      if (selection instanceof TextSelection || selection instanceof NodeSelection) {
        const anchor = cellAtPosition(selection.$anchor), head = cellAtPosition(selection.$head)
        if (!anchor || !head || anchor.pos !== head.pos || anchor.slot !== head.slot) return null
        const at = head.pos + tableIndex(head.node).offsets.get(head.slot)!
        return DecorationSet.create(state.doc, [
          Decoration.node(at, at + head.slot.cell.nodeSize, { class: 'table-cell-active' }),
        ])
      }
      if (!(selection instanceof TableRangeSelection)) return null
      const { rect, pos, table } = selection.area
      return DecorationSet.create(state.doc, rect.cells.map(slot => {
        const at = pos + table.offsets.get(slot)!
        return Decoration.node(at, at + slot.cell.nodeSize, { class: 'table-cell-selected' })
      }))
    },
  },
})

export function createTableRangeDragGuard() {
  let drag: AbortController | null = null

  function finish() {
    drag?.abort()
    drag = null
  }

  function dragstart(view: EditorView, event: DragEvent) {
    if (!(view.state.selection instanceof TableRangeSelection)) return false
    event.preventDefault()
    finish()
    drag = new AbortController()
    const { signal } = drag
    // Chromium may start selecting text even outside the editor.
    view.root.addEventListener('selectstart', e => e.preventDefault(), { signal })
    // ProseMirror still handles mousemove and mouseup. Release the guard
    // in the bubble phase after its mouseup listener on the same root.
    view.root.addEventListener('mouseup', finish, { signal })
    view.root.addEventListener('pointerdown', finish, { capture: true, signal })
    view.root.addEventListener('mousedown', finish, { capture: true, signal })
    view.root.addEventListener('pointercancel', finish, { signal })
    view.dom.addEventListener('blur', finish, { signal })
    view.dom.ownerDocument.defaultView?.addEventListener('blur', finish, { signal })
    return true
  }

  return new Plugin({
    props: { handleDOMEvents: { dragstart } },
    filterTransaction(tr) {
      if (!drag || !tr.selectionSet || tr.docChanged || tr.storedMarksSet) return true
      return tr.getMeta('pointer') !== true
    },
    view: () => ({ destroy: finish }),
  })
}
