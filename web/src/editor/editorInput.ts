import { createParagraphNear } from 'prosemirror-commands'
import { GapCursor } from 'prosemirror-gapcursor'
import { deleteBlock, deletableBlock, dispatchBlockChange } from './blockDeletion.ts'
import { afterBlock, blockEndFallback, listParagraphCursor } from './blockPosition.ts'
import type { Node as PMNode, ResolvedPos } from 'prosemirror-model'
import { liftListItem } from 'prosemirror-schema-list'
import { NodeSelection, Plugin, Selection, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import { canJoin, liftTarget } from 'prosemirror-transform'
import type { EditorView } from 'prosemirror-view'
import { paragraphCommand } from './commands.ts'
import { deleteInline } from './inlineDeletion.ts'
import { schema } from './schema.ts'
import { nextCell } from './tableCommands.ts'

const n = schema.nodes
const advanceCell = nextCell(1)
const outdentListItem = liftListItem(n.list_item)

// Keep string indices aligned with PM offsets, including invisible SSDF atoms.
function inlineText(paragraph: PMNode) {
  return paragraph.textBetween(0, paragraph.content.size, '', node => node.type === n.hard_break ? '\n' : ' ')
}

// Remove whitespace and breaks without discarding keyed empty leaves/wrappers.
function clearEmptyItemText(tr: Transaction, from: number, to: number) {
  const atoms: number[] = []
  tr.doc.nodesBetween(from, to, (node, pos) => { if (node.type === n.empty_inline) atoms.push(pos) })
  for (const pos of atoms.reverse()) {
    tr.delete(pos + 1, to)
    to = pos
  }
  return tr.delete(from, to)
}

function markdownTransaction(state: EditorState, text: string) {
  const { $from } = state.selection
  if ($from.parentOffset !== text.length || /[\r\n]/.test(text)) return null
  const paragraph = $from.parent
  const plain = paragraph.children.every(node => node.isText && node.marks.every(mark => mark.type === schema.marks.text_key))
  if (text === '---' && plain) {
    const rule = n.horizontal_rule.create({ key: paragraph.attrs.key })
    const tr = state.tr.replaceWith($from.before(), $from.after(), rule)
    const next = afterBlock(tr.doc, $from.before() + rule.nodeSize)
    return next ? tr.setSelection(next) : tr
  }
  const match = /^(#{1,6}|[-*+]|1\.) /.exec(text)
  if (!match) return null
  for (let depth = 1; depth < $from.depth; depth++) {
    const type = $from.node(depth).type
    if (type !== n.root_section && type !== n.section && type !== n.quote) return null
  }
  if (paragraph.textBetween(0, match[0].length) !== match[0]) return null
  const payload = paragraph.content.cut(match[0].length)
  const title = payload.textBetween(0, payload.size)
  if (!title.trim()) return null
  const body = n.paragraph.create()
  let block: PMNode
  let cursor: number
  const start = $from.before()
  if (match[1].startsWith('#')) {
    if (!plain) return null
    const heading = n.heading.create({ level: match[1].length }, schema.text(title))
    block = n.section.create({ anchor: paragraph.attrs.key }, [heading, body])
    cursor = start + 1 + heading.nodeSize + 1
  } else {
    const item = n.list_item.create(null, paragraph.copy(payload))
    const list = match[1] === '1.' ? n.ordered_list : n.bullet_list
    block = list.create(null, [item, n.list_item.create(null, body)])
    cursor = start + 1 + item.nodeSize + 2
  }
  const tr = state.tr.replaceWith(start, $from.after(), block)
  return tr.setSelection(TextSelection.create(tr.doc, cursor))
}

function hardBreak(state: EditorState) {
  const { $from, $to } = state.selection
  const inherited = state.selection.empty ? $from.marks() : $from.marksAcross($to)
  const marks = state.storedMarks ?? inherited ?? $from.marks()
  return state.tr.replaceSelectionWith(n.hard_break.create(null, null, marks), false).ensureMarks(marks)
}

function siblingParagraphs($from: ResolvedPos, $to: ResolvedPos) {
  const depth = $from.depth - 1
  if ($to.depth !== $from.depth || $from.sharedDepth($to.pos) !== depth) return false
  const container = $from.node(depth)
  if (container.type !== n.root_section && container.type !== n.section && container.type !== n.quote) return false
  for (let i = $from.index(depth); i <= $to.index(depth); i++) {
    if (container.child(i).type !== n.paragraph) return false
  }
  return true
}

function backspace(view: EditorView) {
  const { state } = view
  const { selection } = state
  if (selection instanceof NodeSelection && deletableBlock(selection.node)) return deleteBlock(view, selection.from)
  const cursor = selection instanceof TextSelection && selection.$cursor
  if (!cursor || cursor.parent.content.size) return false
  const type = cursor.parent.type
  if (type === n.code_block) return deleteBlock(view, cursor.before())
  if (type === n.heading) return paragraphCommand(state, tr => dispatchBlockChange(view, tr))
  if (type !== n.paragraph) return false

  const container = cursor.node(-1)
  if (container.type === n.list_item && container.childCount === 1) {
    if (cursor.node(-3).type === n.list_item) {
      return outdentListItem(state, tr => dispatchBlockChange(view, tr))
    }

    const list = cursor.node(-2)
    const itemIndex = cursor.index(-2)
    if (itemIndex > 0 && itemIndex < list.childCount - 1) {
      const from = cursor.before(-1)
      const tr = state.tr.delete(from, cursor.after(-1))
      const previous = Selection.findFrom(tr.doc.resolve(from), -1, true)
      if (!previous) return false
      dispatchBlockChange(view, tr.setSelection(previous))
      return true
    }

    const range = cursor.blockRange()
    const target = range && liftTarget(range)
    if (!range || target === null) return false
    dispatchBlockChange(view, state.tr.lift(range, target))
    return true
  }

  const from = cursor.before()
  const tr = state.tr.delete(from, cursor.after())
  const boundary = tr.doc.resolve(from)
  const fallback = blockEndFallback(boundary.nodeBefore)
  const previous = fallback ? afterBlock(tr.doc, from) : Selection.findFrom(boundary, -1)
  if (previous) tr.setSelection(previous)
  else if (!fallback) return false
  // Rejoin a list split by the paragraph without adding an empty list item.
  const list = boundary.nodeBefore?.type
  if ((list === n.bullet_list || list === n.ordered_list) && boundary.nodeAfter?.type === list && canJoin(tr.doc, from)) {
    tr.join(from)
  }
  dispatchBlockChange(view, tr)
  return true
}

function enter(view: EditorView, lineBreak: boolean) {
  const { state } = view
  const { selection } = state
  const { $from, $to } = selection
  if (selection instanceof NodeSelection && selection.node.isBlock) {
    return lineBreak || createParagraphNear(state, view.dispatch)
  }
  // Keep range selections across unrelated sections, cells or list items intact.
  if (!(selection instanceof TextSelection) || (!$from.sameParent($to) && !siblingParagraphs($from, $to))) return true
  const type = $from.parent.type
  function apply(tr: Transaction) {
    view.dispatch(tr.scrollIntoView())
    return true
  }
  if (type === n.code_block) return apply(state.tr.insertText('\n'))
  if (type === n.table_header || type === n.table_cell) {
    if (lineBreak) return apply(hardBreak(state))
    advanceCell(state, view.dispatch)
    // Consume Enter at the last cell too, where there is no next selection.
    return true
  }
  if (type === n.heading || type === n.root_heading) {
    return lineBreak || apply(state.tr.deleteSelection().split($from.pos, 1, [{ type: n.paragraph }]))
  }
  if (type !== n.paragraph) return false
  if (lineBreak) return apply(hardBreak(state))

  const text = inlineText($from.parent)
  if (selection.empty) {
    const converted = markdownTransaction(state, text)
    if (converted) {
      dispatchBlockChange(view, converted)
      return true
    }
  }
  const inItem = $from.node(-1).type === n.list_item
  if (inItem && selection.empty && !text.trim() && $from.node(-1).childCount === 1) {
    return outdentListItem(state, tr => {
      const cursor = tr.selection.$from
      apply(clearEmptyItemText(tr, cursor.start(), cursor.end()))
    })
  }
  const tr = state.tr.deleteSelection()
  const after = inItem ? [{ type: n.list_item }, { type: n.paragraph }] : [{ type: n.paragraph }]
  return apply(tr.split(tr.selection.from, after.length, after).ensureMarks(state.storedMarks ?? $from.marks()))
}

// ProseMirror may replay input as a synthetic keydown. Match each acknowledgement
// to the key and view that handled the original event.
type EditorKey = 'Enter' | 'Backspace' | 'Delete'
type PendingInput =
  | { source: 'keydown' | 'beforeinput'; key: EditorKey }
  | { source: 'ime' | 'compositionend' | 'modified' }
const pending = new WeakMap<EditorView, PendingInput>()

function isEditorKey(key: string): key is EditorKey {
  return key === 'Enter' || key === 'Backspace' || key === 'Delete'
}

function edit(view: EditorView, key: EditorKey, shift: boolean) {
  if (key === 'Enter') return enter(view, shift)
  if (deleteInline(view, key === 'Backspace')) return true
  if (key === 'Backspace') return backspace(view)

  // Forward delete from a gap would otherwise select the entire list.
  const { state } = view
  const { selection } = state
  if (shift || !(selection instanceof GapCursor) || blockEndFallback(selection.$head.nodeBefore) ||
      blockEndFallback(selection.$head.nodeAfter) !== 'lastParagraphEnd') return false
  const first = listParagraphCursor(selection.$head, 'first')
  if (first) view.dispatch(state.tr.setSelection(first).scrollIntoView())
  return true
}

export const editorInputPlugin = new Plugin({
  props: {
    handleKeyDown(view, event) {
      const { key } = event
      if (!isEditorKey(key) || event.altKey || event.metaKey || event.ctrlKey || event.defaultPrevented ||
          event.isComposing || event.keyCode === 229 || view.composing || view.editable === false) return false
      const previous = pending.get(view)
      if (event.target === null && previous?.source === 'beforeinput' && previous.key === key) {
        pending.delete(view)
        return true
      }
      if (!edit(view, key, event.shiftKey)) return false
      pending.set(view, { source: 'keydown', key })
      return true
    },
    handleDOMEvents: {
      keydown(view, event) {
        const previous = pending.get(view)
        pending.delete(view)
        const editingKey = isEditorKey(event.key)
        if (event.keyCode === 229 || (editingKey && (event.isComposing || view.composing || previous?.source === 'compositionend'))) {
          pending.set(view, { source: 'ime' })
          // Let the IME receive the key without running the later keymap.
          return true
        }
        const shiftDelete = event.key === 'Delete' && event.shiftKey && view.state.selection instanceof GapCursor
        if (editingKey && (event.altKey || event.metaKey || event.ctrlKey || shiftDelete)) pending.set(view, { source: 'modified' })
        return false
      },
      compositionend(view) {
        // WebKit may report compositionend just before the confirming Enter.
        pending.set(view, { source: 'compositionend' })
        setTimeout(() => { if (pending.get(view)?.source === 'compositionend') pending.delete(view) }, 0)
        return false
      },
      keyup(view) {
        // The synthetic keydown can arrive after the native keyup.
        if (pending.get(view)?.source !== 'beforeinput') pending.delete(view)
        return false
      },
      blur(view) {
        pending.delete(view)
        return false
      },
      beforeinput(view, event) {
        const previous = pending.get(view)
        let key: EditorKey
        if (event.inputType === 'deleteContentBackward') key = 'Backspace'
        else if (event.inputType === 'deleteContentForward') key = 'Delete'
        else if (event.inputType === 'insertParagraph' || event.inputType === 'insertLineBreak') key = 'Enter'
        else {
          if (previous?.source !== 'compositionend') pending.delete(view)
          return false
        }
        pending.delete(view)
        if (event.defaultPrevented || !event.cancelable || event.isComposing || view.composing || view.editable === false ||
            previous?.source === 'ime' || previous?.source === 'compositionend' || previous?.source === 'modified') return false
        const handledOnKeyDown = previous?.source === 'keydown' && previous.key === key
        if (!handledOnKeyDown && !edit(view, key, event.inputType === 'insertLineBreak')) return false
        pending.set(view, { source: 'beforeinput', key })
        event.preventDefault()
        return true
      },
    },
  },
})
