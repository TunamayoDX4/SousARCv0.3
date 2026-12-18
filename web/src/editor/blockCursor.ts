import { GapCursor, gapCursor } from 'prosemirror-gapcursor'
import { isHistoryTransaction, redoDepth } from 'prosemirror-history'
import { NodeSelection, Plugin, Selection, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import { ReplaceStep } from 'prosemirror-transform'
import type { EditorView } from 'prosemirror-view'
import { singleCell } from './cellParagraph.ts'
import { afterBlock, blockEndFallback } from './blockPosition.ts'

const containers = 'section, blockquote, ul, ol, li, .reader-frame, .reader-frame-body'
const blocks = '.sousarc-code, pre, .reader-table, .editor-image, hr, blockquote, ul, ol, .reader-frame'

type BlockBounds = { child: Element; rect: DOMRect }

// Prefer the box under the pointer. In the surrounding margin use the
// nearest right or bottom edge, keeping the same column within a row.
function blockBox(parent: Element, x: number, y: number) {
  let rowTop: number | undefined
  let rightMargin: BlockBounds | null = null
  let lowerMargin: BlockBounds | null = null
  let above: BlockBounds | null = null
  const horizontalGap = (rect: DOMRect) => Math.max(0, rect.left - x, x - rect.right)
  for (const child of parent.children) {
    if (child.classList.contains('ProseMirror-widget')) continue
    const rect = child.getBoundingClientRect()
    if ((!rect.width && !rect.height) || y < rect.top) continue
    if (y >= rect.bottom) {
      if (x >= rect.left && x < rect.right && (!above || rect.bottom > above.rect.bottom)) above = { child, rect }
      if (!lowerMargin || rect.bottom > lowerMargin.rect.bottom ||
          (rect.bottom === lowerMargin.rect.bottom && horizontalGap(rect) < horizontalGap(lowerMargin.rect))) {
        lowerMargin = { child, rect }
      }
      continue
    }
    rowTop = Math.max(rowTop ?? rect.top, rect.top)
    if (x < rect.left) continue
    if (x < rect.right) return { child, rect }
    if (!rightMargin || rect.right > rightMargin.rect.right) rightMargin = { child, rect }
  }
  // A shorter block can end above the pointer while its neighbour is
  // still beside it. Do not jump sideways or back to a previous row.
  if (above && lowerMargin && above.rect.bottom > (rowTop ?? lowerMargin.rect.top)) return above
  return rowTop === undefined ? lowerMargin : rightMargin
}

// Sections are transparent. Leaving a frame/quote/list targets the whole container,
// while a gap between its children stays in that quote/list item.
function blockAt(view: EditorView, x: number, y: number) {
  let parent = view.dom.firstElementChild
  if (!parent) return null
  const pastEnd = y >= parent.getBoundingClientRect().bottom
  for (;;) {
    const box = blockBox(parent, x, y)
    if (!box) return null
    const { child, rect } = box
    if (!pastEnd && x < rect.left) return null
    if ((child.matches(blocks) && (y >= rect.bottom || x >= rect.right)) ||
        (pastEnd && y >= rect.bottom && child.matches('p, .reader-heading'))) {
      const index = Array.from(parent.childNodes).indexOf(child)
      return view.posAtDOM(parent, index + 1, -1)
    }
    if (!child.matches(containers)) return null
    parent = child
  }
}

// The stage owns the margin outside the editable DOM. Wait for a real click
// so a text/table drag ending in that margin doesn't collapse the selection.
function exteriorClicks(view: EditorView) {
  const stage = view.dom.closest<HTMLElement>('.richtext-stage') ?? view.dom
  const owner = stage.ownerDocument
  let pending: AbortController | null = null
  function cancel() {
    pending?.abort()
    pending = null
  }
  function down(event: PointerEvent) {
    const { target, clientX: x, clientY: y, pointerId } = event
    if (!event.isPrimary || event.button !== 0 || event.buttons !== 1 || !canPlaceCursor(event)) return
    if (target !== stage && target !== view.dom &&
        (!(target instanceof Element) || !view.dom.contains(target) || !target.matches(containers))) return
    const pos = blockAt(view, x, y)
    if (pos === null) return
    // Prevent the compatibility mousedown from selecting a nearby node.
    event.preventDefault()
    pending = new AbortController()
    const options = { capture: true, signal: pending.signal }
    const moved = (point: PointerEvent) => Math.hypot(point.clientX - x, point.clientY - y) > 4
    const interrupt = (point: PointerEvent) => { if (point.pointerId === pointerId) cancel() }
    owner.addEventListener('pointermove', point => {
      if (point.pointerId === pointerId &&
          (point.buttons !== 1 || moved(point) || point.getCoalescedEvents?.().some(moved))) cancel()
    }, options)
    owner.addEventListener('pointerup', point => {
      if (point.pointerId !== pointerId) return
      cancel()
      if (point.button !== 0 || moved(point) || !canPlaceCursor(point) || !point.composedPath().includes(stage) ||
          blockAt(view, point.clientX, point.clientY) !== pos) return
      const { state } = view
      const next = afterBlock(state.doc, pos)
      if (!next) return
      view.dispatch(state.tr.setSelection(next).scrollIntoView())
      view.focus()
    }, options)
    // A new press cancels even when a table handler suppresses its mousedown.
    owner.addEventListener('pointerdown', cancel, options)
    owner.addEventListener('pointercancel', interrupt, options)
    owner.addEventListener('lostpointercapture', interrupt, options)
    owner.addEventListener('dragstart', cancel, options)
    owner.addEventListener('keydown', key => { if (key.key === 'Escape') cancel() }, options)
    stage.addEventListener('blur', cancel, options)
    owner.defaultView?.addEventListener('blur', cancel, { signal: pending.signal })
  }
  function canPlaceCursor(event: PointerEvent) {
    return !event.defaultPrevented && view.editable && !view.composing &&
      !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey
  }
  stage.addEventListener('pointerdown', down)
  return {
    update(view: EditorView, previous: EditorState) {
      if (previous.doc !== view.state.doc) cancel()
    },
    destroy() {
      cancel()
      stage.removeEventListener('pointerdown', down)
    },
  }
}

function paragraph(view: EditorView) {
  const { state } = view
  const pos = state.selection.from
  const tr = state.tr.insert(pos, state.schema.nodes.paragraph.create())
  view.dispatch(tr.setSelection(TextSelection.create(tr.doc, pos + 1)).scrollIntoView())
  return true
}

function previousSelection(selection: Selection, transactions: readonly Transaction[]) {
  for (const tr of transactions) if (tr.docChanged) selection = selection.map(tr.doc, tr.mapping)
  if (!(selection instanceof GapCursor) || !blockEndFallback(selection.$head.nodeBefore)) return selection
  // Inserting a list at a gap can map the old gap to the same unusable end.
  // Walk back over lists without a destination, staying inside this parent.
  let $pos = selection.$head
  for (;;) {
    const next = afterBlock($pos.doc, $pos.pos)
    if (next || !$pos.nodeBefore) return next
    $pos = $pos.doc.resolve($pos.pos - $pos.nodeBefore.nodeSize)
  }
}

// Use the package's caret and composition support only. Its general click and
// arrow handlers would also create gaps between ordinary text paragraphs.
const gap = gapCursor()
export const blockCursorPlugin = new Plugin({
  view: exteriorClicks,
  appendTransaction(transactions, before, state) {
    const { selection } = state
    if (selection instanceof GapCursor) {
      if (!blockEndFallback(selection.$head.nodeBefore)) return
      const next = afterBlock(state.doc, selection.head) ?? previousSelection(before.selection, transactions)
      if (next && !selection.eq(next)) return state.tr.setSelection(next).setMeta('addToHistory', false)
      return
    }

    // History computes the redo selection with Selection.near(). At the end
    // of a section this selects the rule or image itself, so typing would erase it.
    const history = transactions.find(isHistoryTransaction)
    if (!history) return
    const { horizontal_rule, image } = state.schema.nodes
    const step = history.steps.find(s => {
      if (!(s instanceof ReplaceStep) || s.slice.size !== 1) return false
      const type = s.slice.content.firstChild?.type
      return type === horizontal_rule || type === image
    })
    if (!(step instanceof ReplaceStep) || state.doc.nodeAt(step.from)?.type !== step.slice.content.firstChild?.type) return
    // Undoing deletion must restore the selected image.
    if (step.slice.content.firstChild?.type === image && redoDepth(state) >= redoDepth(before)) return
    if (!selection.eq(Selection.near(state.doc.resolve(step.from + 1)))) return
    const next = afterBlock(state.doc, step.from + 1)
    if (next && !selection.eq(next)) return state.tr.setSelection(next)
  },
  props: {
    decorations: gap.props.decorations,
    handleKeyDown(view, event) {
      const { state } = view
      if (!view.editable || event.defaultPrevented || view.composing || event.isComposing || event.keyCode === 229 ||
          event.metaKey || event.altKey || event.ctrlKey) return false
      const { selection } = state
      if (singleCell(selection) && (selection instanceof GapCursor || selection instanceof NodeSelection)) return false
      if (selection instanceof NodeSelection && selection.node.type === state.schema.nodes.image &&
          !event.shiftKey && (event.key === 'ArrowRight' || event.key === 'ArrowDown')) {
        const next = afterBlock(state.doc, selection.to)
        if (next) view.dispatch(state.tr.setSelection(next).scrollIntoView())
        return !!next
      }
      if (!(selection instanceof GapCursor)) return false
      if (event.key === 'Enter') return paragraph(view)
      if (event.shiftKey) return false
      const dir = event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1
        : event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1 : 0
      if (!dir) return false
      const next = Selection.findFrom(state.selection.$head, dir)
      if (next) view.dispatch(state.tr.setSelection(next).scrollIntoView())
      return true
    },
    handleDOMEvents: {
      beforeinput(view, event) {
        if (!(view.state.selection instanceof GapCursor) || !view.editable || event.defaultPrevented) return false
        if (event.inputType === 'insertCompositionText') return gap.props.handleDOMEvents!.beforeinput!.call(gap, view, event)
        if (event.isComposing || view.composing || !event.cancelable) return false
        if (event.inputType === 'insertParagraph' || event.inputType === 'insertLineBreak') {
          if (singleCell(view.state.selection)) return false
          event.preventDefault()
          return paragraph(view)
        }
        if (event.inputType !== 'insertText' || !event.data) return false
        event.preventDefault()
        view.dispatch(view.state.tr.insertText(event.data).scrollIntoView())
        return true
      },
    },
  },
})
