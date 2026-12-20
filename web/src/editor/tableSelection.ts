import { isHistoryTransaction } from 'prosemirror-history'
import { Fragment, Slice, type Node as PMNode, type ResolvedPos } from 'prosemirror-model'
import { NodeSelection, Plugin, Selection, SelectionRange, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import { ReplaceStep, type Mappable } from 'prosemirror-transform'
import { Decoration, DecorationSet, type EditorView } from 'prosemirror-view'
import { cellAtPosition, makeTable, selectedTable, tableIndex, type CellSlot } from './tableModel.ts'
import { schema } from './schema.ts'
import { cellStartSelection } from './tableCellContent.ts'
import { inlineCellSlice, rejectedTableSlice } from './tableClipboard.ts'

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
  override visible = false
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
  override get $from() { return this.$anchor.min(this.$head) }
  override get $to() { return this.$anchor.max(this.$head) }
  override get empty() { return false }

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

  override getBookmark() { return rangeBookmark(this.anchor, this.head) }
  toJSON() { return { type: 'ssdf-table-range', anchor: this.anchor, head: this.head } }
  static override fromJSON(doc: PMNode, json: { anchor: number; head: number }) {
    return rangeBookmark(json.anchor, json.head).resolve(doc)
  }

  // Replace only the inline content of the selected owners. Schema fitting a
  // block slice at a cell boundary could otherwise split or remove the table.
  override replace(tr: Transaction, content = Slice.empty) {
    // Formula cells are replaced as whole owners by the clipboard/delete handlers.
    // Inline fitting here could clear only the ordinary cells in a mixed selection.
    if (this.area.rect.cells.some(s => s.cell.type === schema.nodes.function_cell)) return
    if (content !== Slice.empty) {
      if (this.area.rect.partial.length) return
      content = inlineCellSlice(content)
      if (content === rejectedTableSlice || !content.size) return
    }
    const mapFrom = tr.steps.length
    const [{ $from, $to }, ...rest] = this.ranges
    tr.replace($from.pos, $to.pos, content)
    const end = $from.pos + content.size, afterHead = tr.steps.length
    for (const range of rest) {
      const mapping = tr.mapping.slice(mapFrom)
      tr.replace(mapping.map(range.$from.pos), mapping.map(range.$to.pos), Slice.empty)
    }
    tr.setSelection(TextSelection.create(tr.doc, tr.mapping.slice(afterHead).map(end)))
  }

  override replaceWith(tr: Transaction, node: PMNode) {
    this.replace(tr, new Slice(Fragment.from(node), 0, 0))
  }

  override content() {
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

// An image-only cell has no text to place a caret in. For mixed cells the
// caret must remain reachable on either side of an inline image.
export function cellPointSelection(point: ResolvedPos): Selection {
  if (point.parent.type === schema.nodes.function_cell) return NodeSelection.create(point.doc, point.start())
  const image = schema.nodes.inline_image
  if (cellAtPosition(point) && point.parent.childCount && point.parent.children.every(node => node.type === image)) {
    if (point.nodeAfter?.type === image) return NodeSelection.create(point.doc, point.pos)
    if (point.nodeBefore?.type === image) return NodeSelection.create(point.doc, point.pos - point.nodeBefore.nodeSize)
  }
  return point.parent.isTextblock ? new TextSelection(point) : Selection.near(point)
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
  const selection = tableRange(view.state.selection)
  if (!selection?.area.rect.partial.length) return false
  event.preventDefault()
  return true
}

// The cell pointer handler places a text caret for mixed cells so dragging
// across an image remains possible. A completed click on the actual image
// selects the atom, while a drag's nonempty text or rectangle range survives.
function selectCellImage(view: EditorView, event: MouseEvent) {
  if (!view.editable || event.button !== 0 || event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return false
  const { selection, doc } = view.state
  if (!selection.empty && !(selection instanceof NodeSelection)) return false
  const image = (event.target as Element | null)?.closest?.('.editor-inline-image')
  if (!image || !view.dom.contains(image)) return false
  const pos = view.posAtDOM(image, 0)
  if (doc.nodeAt(pos)?.type !== schema.nodes.inline_image || !cellAtPosition(doc.resolve(pos))) return false
  const next = NodeSelection.create(doc, pos)
  if (!selection.eq(next)) view.dispatch(view.state.tr.setSelection(next).setMeta('pointer', true))
  event.preventDefault()
  return true
}

export const tableSelectionPlugin = new Plugin({
  appendTransaction(transactions, before, state) {
    const { selection, doc } = state
    const history = transactions.find(isHistoryTransaction)
    const step = history?.steps.length === 1 && history.steps[0]
    // Redo uses the end of the replaced node as its bookmark, which can
    // land in the next cell. Only correct a whole, same-owner replacement.
    if (step instanceof ReplaceStep && !step.slice.openStart && !step.slice.openEnd && step.slice.content.childCount === 1) {
      const old = before.doc.nodeAt(step.from)
      const cell = doc.nodeAt(step.from)
      if (old && cell && step.to === step.from + old.nodeSize && old.attrs.key === cell.attrs.key &&
          (old.type === schema.nodes.function_cell || cell.type === schema.nodes.function_cell) &&
          selection.$from.parent !== cell) {
        return state.tr.setSelection(cellStartSelection(doc, step.from))
      }
    }
    // Native Home/End and pointer placement can leave a caret beside the
    // read-only atom. There is no editable text on either side of it.
    if (selection instanceof TextSelection && selection.$from.sameParent(selection.$to) &&
        selection.$from.parent.type === schema.nodes.function_cell) {
      return state.tr.setSelection(cellPointSelection(selection.$from))
    }
    return undefined
  },
  props: {
    handleDOMEvents: { copy: rejectPartialCopy, cut: rejectPartialCopy, click: selectCellImage },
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
