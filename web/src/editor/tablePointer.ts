import type { ResolvedPos } from 'prosemirror-model'
import { Plugin, TextSelection, type Selection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { cellAtPoint, selectedTextAt } from './editorCoordinates.ts'
import { cellPointSelection, TableRangeSelection } from './tableSelection.ts'
import { cellAtPosition } from './tableModel.ts'

function select(view: EditorView, selection: Selection) {
  if (!selection.eq(view.state.selection)) view.dispatch(view.state.tr.setSelection(selection).setMeta('pointer', true))
}

function wordAt(view: EditorView, point: ResolvedPos, x: number) {
  const { parent, parentOffset } = point
  // Give inline atoms and hard breaks one code unit, just like the document.
  const text = parent.textBetween(0, parent.content.size, '', '\uFFFC')
  const words = new Intl.Segmenter('ja', { granularity: 'word' }).segment(text)
  const offset = x < view.coordsAtPos(point.pos).left ? parentOffset - 1 : parentOffset
  const word = words.containing(Math.max(0, Math.min(offset, text.length - 1)))
  if (!word) return new TextSelection(point)
  const start = point.start() + word.index
  return TextSelection.create(point.doc, start, start + word.segment.length)
}

// Project onto the visible part of the cell area, staying inside its border.
// Only scroll as far as the hidden part of the table in that direction.
function project(value: number, start: number, end: number, low: number, high: number) {
  const min = Math.max(start, low), max = Math.min(end, high)
  const inset = Math.min(1, (max - min) / 2)
  const point = Math.max(min + inset, Math.min(value, max - inset))
  const scroll = value < low ? Math.max(-16, Math.min(0, start - low)) :
    value >= high ? Math.min(16, Math.max(0, end - high)) : 0
  return { point, scroll }
}

function visiblePoint(table: HTMLTableElement, reader: HTMLElement, stage: HTMLElement, event: PointerEvent) {
  // Row bounds exclude the caption and don't depend on which cells span rows.
  const first = table.rows[0].getBoundingClientRect()
  const last = table.rows[table.rows.length - 1].getBoundingClientRect()
  const left = reader.getBoundingClientRect().left + reader.clientLeft
  const top = stage.getBoundingClientRect().top + stage.clientTop
  const viewport = stage.ownerDocument.documentElement
  return {
    x: project(event.clientX, first.left, first.right, Math.max(0, left), Math.min(viewport.clientWidth, left + reader.clientWidth)),
    y: project(event.clientY, first.top, last.bottom, Math.max(0, top), Math.min(viewport.clientHeight, top + stage.clientHeight)),
  }
}

export function createTablePointerPlugin() {
  let cancel: (() => void) | undefined
  let clickPoint: ResolvedPos | undefined

  function finish() {
    cancel?.()
    cancel = undefined
    clickPoint = undefined
  }

  function pointerdown(view: EditorView, down: PointerEvent) {
    finish()
    if (!view.editable || view.composing || down.defaultPrevented || down.button !== 0 ||
        !down.isPrimary || down.pointerType !== 'mouse' || down.shiftKey || down.ctrlKey || down.altKey || down.metaKey) return false
    // Let ProseMirror's atom click handling select an inline atom directly.
    if ((down.target as Element | null)?.closest?.('span.editor-inline-image, .editor-reference, [data-ssdf-reference]')) return false
    const anchor = cellAtPoint(view, down.clientX, down.clientY)
    if (!anchor) return false
    const table = anchor.cell.closest('table')
    const reader = anchor.cell.closest<HTMLElement>('.reader-table')
    if (!table || !reader) return false
    const stage = view.dom.closest<HTMLElement>('.richtext-stage') ?? view.dom
    const { selection } = view.state
    const anchorSelection = cellPointSelection(anchor.point)
    const anchorPoint = anchorSelection.$anchor
    const inside = selection instanceof TableRangeSelection && selection.containsCell(anchor.point)
    // A third click may land on the word selected by the second. Observe the
    // click count even when the browser owns the selected text drag.
    const text = selectedTextAt(view, anchor.cell, down.clientX, down.clientY)
    const nativeText = text && [text.$from, text.$to].every(point => {
      const owner = cellAtPosition(point)
      return owner?.pos === anchor.pos && owner.slot === anchor.slot
    })
    if (nativeText) select(view, text)
    else {
      down.preventDefault()
      // focus() synchronizes the current selection. Leaving the old code
      // selection in place would send focus straight back to CodeMirror.
      if (!inside) select(view, anchorSelection)
      view.focus()
    }

    const listeners = new AbortController()
    const options = { capture: true, signal: listeners.signal }
    const win = view.dom.ownerDocument.defaultView!
    let dragged = false
    let frame: number | undefined
    cancel = () => {
      listeners.abort()
      if (frame !== undefined) win.cancelAnimationFrame(frame)
    }

    let pointer = down
    let dx = 0, dy = 0
    const scroll = () => {
      frame = undefined
      const left = reader.scrollLeft, top = stage.scrollTop
      reader.scrollLeft += dx
      stage.scrollTop += dy
      if (reader.scrollLeft !== left || stage.scrollTop !== top) update()
    }

    const update = () => {
      const { x, y } = visiblePoint(table, reader, stage, pointer)
      const hit = cellAtPoint(view, x.point, y.point)
      if (Math.hypot(pointer.clientX - down.clientX, pointer.clientY - down.clientY) > 4 ||
          (hit && hit.slot !== anchor.slot)) dragged = true
      if (!dragged || inside || nativeText) return

      if (hit?.pos === anchor.pos) {
        const head = cellPointSelection(hit.point)
        const rectangle = TableRangeSelection.between(anchorPoint, head.$anchor)
        const text = anchorSelection instanceof TextSelection && head instanceof TextSelection
          ? new TextSelection(anchorPoint, head.$anchor) : null
        select(view, rectangle ?? text ?? anchorSelection)
      }
      dx = x.scroll
      dy = y.scroll
      if ((dx || dy) && frame === undefined && pointer.type !== 'pointerup') frame = win.requestAnimationFrame(scroll)
    }

    const track = (e: Event) => {
      const event = e as PointerEvent
      if (event.pointerId !== down.pointerId) return
      const up = event.type === 'pointerup'
      if (event.type === 'pointercancel' || (!up && !(event.buttons & 1))) return finish()
      pointer = event
      update()
      if (!up) return
      finish()
      if (!dragged) {
        if (inside) select(view, anchorSelection)
        clickPoint = anchorSelection instanceof TextSelection ? anchorPoint : undefined
      }
    }

    for (const name of ['pointermove', 'pointerup', 'pointercancel']) view.root.addEventListener(name, track, options)
    view.root.addEventListener('pointerdown', finish, options)
    view.root.addEventListener('keydown', e => { if ((e as KeyboardEvent).key === 'Escape') finish() }, options)
    view.dom.addEventListener('blur', finish, options)
    win.addEventListener('blur', finish, { signal: listeners.signal })
    return !nativeText
  }

  function click(view: EditorView, event: MouseEvent) {
    const point = clickPoint
    clickPoint = undefined
    if (!point || (event.detail !== 2 && event.detail !== 3)) return false
    event.preventDefault()
    select(view, event.detail === 2 ? wordAt(view, point, event.clientX) :
      TextSelection.create(point.doc, point.start(), point.end()))
    return true
  }

  return new Plugin({
    props: { handleDOMEvents: { pointerdown, click } },
    view: () => ({
      update(view, previous) { if (view.state.doc !== previous.doc || !view.editable || view.composing) finish() },
      destroy: finish,
    }),
  })
}
