import { TextSelection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { cellAtPosition } from './tableModel.ts'

// The nearest caret in the padding may belong to a neighbouring cell.
// Resolve the owner first, then limit the caret to its editable content.
export function pointInCell(view: EditorView, start: number, x: number, y: number) {
  const { doc } = view.state
  const pos = view.posAtCoords({ left: x, top: y })?.pos ?? start
  return doc.resolve(Math.max(start, Math.min(pos, doc.resolve(start).end())))
}

export function cellAtPoint(view: EditorView, x: number, y: number) {
  const cell = view.root.elementFromPoint(x, y)?.closest<HTMLTableCellElement>('td, th')
  if (!cell || !view.dom.contains(cell)) return null
  const point = pointInCell(view, view.posAtDOM(cell, 0), x, y)
  const owner = cellAtPosition(point)
  return owner && { ...owner, cell, point }
}

type DomPoint = { node: Node; offset: number }

// A Range spanning multiple lines can include an entire intervening block's
// border box. Measure only selected text fragments under the pointer, one
// text node at a time, using the editor's selection even when it lacks focus.
export function hitsTextRange(element: Element, start: DomPoint, end: DomPoint, x: number, y: number) {
  const doc = element.ownerDocument
  const selected = doc.createRange()
  selected.setStart(start.node, start.offset)
  selected.setEnd(end.node, end.offset)
  const text = doc.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  const part = doc.createRange()
  for (let node = text.nextNode(); node; node = text.nextNode()) {
    if (!selected.intersectsNode(node)) continue
    part.selectNodeContents(node)
    if (node === start.node) part.setStart(node, start.offset)
    if (node === end.node) part.setEnd(node, end.offset)
    if (part.collapsed) continue
    for (const rect of part.getClientRects()) {
      if (rect.left <= x && x < rect.right && rect.top <= y && y < rect.bottom) return true
    }
  }
  return false
}

export function selectedTextAt(view: EditorView, element: Element, x: number, y: number) {
  const { selection, doc } = view.state
  if (!(selection instanceof TextSelection)) return null
  let text = selection
  // Shift+Arrow can change the visible selection before selectionchange
  // reaches ProseMirror. Only accept a pending range within one textblock.
  // A native range across cells is never evidence of cell membership.
  const owner = element.ownerDocument
  const live = owner?.activeElement === view.dom && !view.composing ? owner.getSelection() : null
  if (live?.anchorNode && live.focusNode && view.dom.contains(live.anchorNode) && view.dom.contains(live.focusNode)) {
    if (live.isCollapsed) return null
    const anchor = view.posAtDOM(live.anchorNode, live.anchorOffset)
    const head = view.posAtDOM(live.focusNode, live.focusOffset)
    if (anchor !== text.anchor || head !== text.head) {
      const $anchor = doc.resolve(anchor), $head = doc.resolve(head)
      if ($anchor.parent.inlineContent && $anchor.sameParent($head)) text = new TextSelection($anchor, $head)
    }
  }
  if (text.empty) return null
  return hitsTextRange(element, view.domAtPos(text.from, 1), view.domAtPos(text.to, -1), x, y) ? text : null
}
