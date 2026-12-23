import { createParagraphNear } from 'prosemirror-commands'
import { GapCursor } from 'prosemirror-gapcursor'
import type { Node as PMNode, ResolvedPos } from 'prosemirror-model'
import { NodeSelection, Plugin, Selection, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { deleteBlock, deletableBlock, dispatchBlockChange } from './blockDeletion.ts'
import { atFoldedHeadingEnd } from './blockFrames.ts'
import { afterBlock, blockEndFallback, listParagraphCursor } from './blockPosition.ts'
import { deleteCellBoundary, singleCell } from './cellParagraph.ts'
import { paragraphCommand } from './commands.ts'
import { deleteInline } from './inlineDeletion.ts'
import { backspaceEmptyItem, deleteListBoundary, enterListItem } from './listInput.ts'
import { isList } from './listTree.ts'
import { schema, unmarkedInline } from './schema.ts'
import { isTableCellSelection, moveInlineImageArrow, moveTableArrow, moveTableRow, tableArrowDirection } from './tableNavigation.ts'

const n = schema.nodes

// Keep string indices aligned with PM offsets, including invisible SSDF atoms.
function inlineText(paragraph: PMNode) {
  return paragraph.textBetween(0, paragraph.content.size, '', node => node.type === n.hard_break ? '\n' : ' ')
}

function paragraphContainer(type: PMNode['type']) {
  return type === n.root_section || type === n.section || type === n.quote ||
    type === n.collapse || type === n.box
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
    if (!paragraphContainer($from.node(depth).type)) return null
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
  if (!paragraphContainer(container.type)) return false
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
  if (container.type === n.list_item &&
      container.children.every((block, i) => i === cursor.index(-1) || isList(block))) {
    return backspaceEmptyItem(view, cursor)
  }

  const from = cursor.before()
  const tr = state.tr.delete(from, cursor.after())
  const boundary = tr.doc.resolve(from)
  const fallback = blockEndFallback(boundary.nodeBefore)
  const previous = fallback ? afterBlock(tr.doc, from) : Selection.findFrom(boundary, -1)
  if (previous) tr.setSelection(previous)
  else if (!fallback) return false
  dispatchBlockChange(view, tr)
  return true
}

type EnterIntent = 'enter' | 'shift-enter' | 'line-break' | 'table-break' | 'after-table'

function enter(view: EditorView, intent: EnterIntent) {
  const { state } = view
  const { selection } = state
  const { $from, $to } = selection
  if (intent === 'after-table') return paragraphCommand(state, view.dispatch, view)
  if (isTableCellSelection(selection)) {
    if (!singleCell(selection)) return true
    if (intent === 'enter' || intent === 'shift-enter') moveTableRow(view, intent === 'shift-enter' ? -1 : 1)
    else if (selection instanceof TextSelection && $from.parent.type !== n.function_cell) {
      view.dispatch(hardBreak(state).scrollIntoView())
    } else if (selection instanceof NodeSelection && unmarkedInline(selection.node)) {
      const tr = state.tr.insert(selection.to, n.hard_break.create())
      view.dispatch(tr.setSelection(TextSelection.create(tr.doc, selection.to + 1)).scrollIntoView())
    }
    return true
  }
  if (intent === 'table-break') return false
  const lineBreak = intent !== 'enter'
  if (selection instanceof NodeSelection && selection.node.isBlock) {
    if (selection.node.type === n.image && !lineBreak) {
      const tr = state.tr.insert(selection.to, n.paragraph.create())
      dispatchBlockChange(view, tr.setSelection(TextSelection.create(tr.doc, selection.to + 1)))
      return true
    }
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
  if (type === n.heading || type === n.root_heading) {
    return lineBreak || apply(state.tr.deleteSelection().split($from.pos, 1, [{ type: n.paragraph }]))
  }
  if (type !== n.paragraph) return false
  if (lineBreak) return apply(hardBreak(state))

  if (selection.empty) {
    const converted = markdownTransaction(state, inlineText($from.parent))
    if (converted) {
      dispatchBlockChange(view, converted)
      return true
    }
  }
  if ($from.node(-1).type === n.list_item) return enterListItem(view)
  const tr = state.tr.deleteSelection()
  return apply(tr.split(tr.selection.from, 1, [{ type: n.paragraph }]).ensureMarks(state.storedMarks ?? $from.marks()))
}

// ProseMirror may replay input as a synthetic keydown. Match each acknowledgement
// to the key and view that handled the original event.
type EditorKey = 'Enter' | 'Backspace' | 'Delete'
type PendingInput =
  | { source: 'keydown' | 'beforeinput'; key: EditorKey }
  | { source: 'native-enter'; intent: EnterIntent }
  | { source: 'ime' | 'compositionend' | 'modified' }
const pending = new WeakMap<EditorView, PendingInput>()

function isEditorKey(key: string): key is EditorKey {
  return key === 'Enter' || key === 'Backspace' || key === 'Delete'
}

function enterIntent(state: EditorState, event: KeyboardEvent): EnterIntent | null {
  if (event.metaKey || event.ctrlKey) return !event.altKey && !event.shiftKey && isTableCellSelection(state.selection)
    ? 'after-table' : null
  if (!event.altKey) return event.shiftKey ? 'shift-enter' : 'enter'
  return !event.shiftKey && !event.getModifierState('AltGraph') && isTableCellSelection(state.selection) ? 'table-break' : null
}

function deleteInput(view: EditorView, key: 'Backspace' | 'Delete', shift: boolean) {
  if (deleteInline(view, key === 'Backspace')) return true
  if (deleteCellBoundary(view, key === 'Backspace')) return true
  if (key === 'Backspace') return backspace(view) || deleteListBoundary(view, true)
  const { state } = view
  const { selection } = state
  if (selection instanceof NodeSelection && (selection.node.type === n.image || selection.node.type === n.block_function || unmarkedInline(selection.node))) return deleteBlock(view, selection.from)
  // The base keymap would join the first hidden paragraph into the visible heading.
  if (atFoldedHeadingEnd(view.state)) return true
  if (deleteListBoundary(view, false)) return true

  // Forward delete from a gap would otherwise select the entire list.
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
      if (event.defaultPrevented ||
          event.isComposing || event.keyCode === 229 || view.composing || view.editable === false) return false
      const arrow = tableArrowDirection(event)
      if (arrow) return moveInlineImageArrow(view, arrow) || moveTableArrow(view, arrow)
      if (!isEditorKey(key)) return false
      const previous = pending.get(view)
      if (event.target === null && (previous?.source === 'beforeinput' || previous?.source === 'keydown') && previous.key === key) {
        if (previous.source === 'beforeinput') pending.delete(view)
        return true
      }
      if (key === 'Enter') {
        const intent = event.target === null && previous?.source === 'native-enter'
          ? previous.intent : enterIntent(view.state, event)
        if (!intent || !enter(view, intent)) return false
      } else if (event.altKey || event.metaKey || event.ctrlKey || !deleteInput(view, key, event.shiftKey)) return false
      pending.set(view, { source: 'keydown', key })
      return true
    },
    handleDOMEvents: {
      keydown(view, event) {
        const previous = pending.get(view)
        pending.delete(view)
        const editingKey = isEditorKey(event.key)
        const composing = event.isComposing || view.composing
        if (event.keyCode === 229 || (editingKey && (composing || previous?.source === 'compositionend')) ||
            (composing && tableArrowDirection(event) && isTableCellSelection(view.state.selection))) {
          pending.set(view, { source: 'ime' })
          // Let the IME receive the key without running the later keymap.
          return true
        }
        if (event.key === 'Enter') {
          // Mobile browsers may send beforeinput or a synthetic Enter in place of handleKeyDown.
          const intent = enterIntent(view.state, event)
          pending.set(view, intent ? { source: 'native-enter', intent } : { source: 'modified' })
        } else if (editingKey) {
          const shiftDelete = event.key === 'Delete' && event.shiftKey && view.state.selection instanceof GapCursor
          if (event.altKey || event.metaKey || event.ctrlKey || shiftDelete) pending.set(view, { source: 'modified' })
        }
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
        if (!handledOnKeyDown) {
          const handled = key === 'Enter'
            ? enter(view, previous?.source === 'native-enter' ? previous.intent :
              event.inputType === 'insertLineBreak' ? 'line-break' : 'enter')
            : deleteInput(view, key, false)
          if (!handled) return false
        }
        pending.set(view, { source: 'beforeinput', key })
        event.preventDefault()
        return true
      },
    },
  },
})
