import { GapCursor, gapCursor } from 'prosemirror-gapcursor'
import { isHistoryTransaction } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import { Plugin, Selection, TextSelection, type Transaction } from 'prosemirror-state'
import { ReplaceStep } from 'prosemirror-transform'
import type { EditorView } from 'prosemirror-view'
import { afterBlock, blockEndFallback } from './blockPosition.ts'

const containers = 'section, blockquote, ul, ol, li'
const blocks = '.sousarc-code, pre, .reader-table, hr, blockquote, ul, ol'

// Follow the vertical stack, including the space up to the next sibling.
// Sections are transparent. Leaving a quote/list targets the whole container,
// while a gap between its children stays in that quote/list item.
function blockAt(view: EditorView, x: number, y: number) {
  let parent = view.dom.firstElementChild
  if (!parent) return null
  const pastEnd = y >= parent.getBoundingClientRect().bottom
  for (;;) {
    const children: ChildNode[] = Array.from(parent.childNodes)
    const index = children.findLastIndex(el => el instanceof Element &&
      !el.classList.contains('ProseMirror-widget') && el.getBoundingClientRect().top <= y)
    const child = children[index]
    if (!(child instanceof Element)) return null
    const rect = child.getBoundingClientRect()
    if (!pastEnd && x < rect.left) return null
    if ((child.matches(blocks) && (y >= rect.bottom || x >= rect.right)) ||
        (pastEnd && child.matches('p, .reader-heading'))) {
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
  let start: { x: number; y: number; pos: number; doc: PMNode } | null = null
  function down(event: MouseEvent) {
    start = null
    const { target, clientX: x, clientY: y } = event
    if (event.button !== 0 || event.defaultPrevented || !view.editable || view.composing ||
        event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
    if (!(target instanceof Element)) return
    if (target !== stage && target !== view.dom && !target.matches(containers)) return
    const pos = blockAt(view, x, y)
    if (pos === null) return
    // ProseMirror otherwise selects and scrolls a nearby node on mousedown.
    event.preventDefault()
    start = { x, y, pos, doc: view.state.doc }
  }
  function click(event: MouseEvent) {
    const origin = start
    start = null
    const { state } = view
    if (!origin || origin.doc !== state.doc || event.defaultPrevented ||
        Math.hypot(origin.x - event.clientX, origin.y - event.clientY) > 4) return
    const next = afterBlock(state.doc, origin.pos)
    if (!next) return
    view.dispatch(state.tr.setSelection(next).scrollIntoView())
    view.focus()
  }
  stage.addEventListener('mousedown', down, true)
  stage.addEventListener('click', click)
  return {
    destroy() {
      stage.removeEventListener('mousedown', down, true)
      stage.removeEventListener('click', click)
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
    // of a section this selects the rule itself, so typing would erase it.
    const history = transactions.find(isHistoryTransaction)
    if (!history) return
    const rule = state.schema.nodes.horizontal_rule
    const step = history.steps.find(s => s instanceof ReplaceStep &&
      s.slice.size === 1 && s.slice.content.firstChild?.type === rule)
    if (!(step instanceof ReplaceStep) || state.doc.nodeAt(step.from)?.type !== rule) return
    if (!selection.eq(Selection.near(state.doc.resolve(step.from + 1)))) return
    const next = afterBlock(state.doc, step.from + 1)
    if (next && !selection.eq(next)) return state.tr.setSelection(next)
  },
  props: {
    decorations: gap.props.decorations,
    handleKeyDown(view, event) {
      const { state } = view
      if (!(state.selection instanceof GapCursor) || !view.editable || event.defaultPrevented ||
          view.composing || event.isComposing || event.keyCode === 229 || event.metaKey || event.altKey || event.ctrlKey) return false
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
