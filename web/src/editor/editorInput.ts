import { createParagraphNear } from 'prosemirror-commands'
import { closeHistory } from 'prosemirror-history'
import type { Node as PMNode, ResolvedPos } from 'prosemirror-model'
import { liftListItem } from 'prosemirror-schema-list'
import { NodeSelection, Plugin, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { schema } from './schema.ts'

const n = schema.nodes

// Keep string indices aligned with PM offsets, including invisible SSDF atoms.
function inlineText(paragraph: PMNode) {
  return paragraph.textBetween(0, paragraph.content.size, '', node => node.type === n.hard_break ? '\n' : ' ')
}

function blankLine(text: string, offset: number) {
  const previous = offset ? text.lastIndexOf('\n', offset - 1) : -1
  const next = text.indexOf('\n', offset)
  const end = next < 0 ? text.length : next
  if (text.slice(previous + 1, end).trim()) return null
  // Both adjacent breaks delimit this same empty line. The new block
  // boundary takes their place, even when more text follows the cursor.
  return { from: Math.max(0, previous), to: next < 0 ? end : next + 1 }
}

// Remove whitespace and breaks without discarding keyed empty leaves/wrappers.
function clearBlankLine(tr: Transaction, from: number, to: number) {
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
  const match = /^(#{1,6}|[-*+]|1\.) /.exec(text)
  if (!match) return null
  for (let depth = 1; depth < $from.depth; depth++) {
    const type = $from.node(depth).type
    if (type !== n.root_section && type !== n.section && type !== n.quote) return null
  }
  const paragraph = $from.parent
  if (paragraph.textBetween(0, match[0].length) !== match[0]) return null
  const payload = paragraph.content.cut(match[0].length)
  const title = payload.textBetween(0, payload.size)
  if (!title.trim()) return null
  const body = n.paragraph.create()
  let block: PMNode
  let cursor: number
  const start = $from.before()
  if (match[1].startsWith('#')) {
    if (paragraph.children.some(node => !node.isText || node.marks.some(mark => mark.type !== schema.marks.text_key))) return null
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
  return closeHistory(tr.setSelection(TextSelection.create(tr.doc, cursor)))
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

function enter(view: EditorView, shift: boolean) {
  const { state } = view
  const { selection } = state
  const { $from, $to } = selection
  if (selection instanceof NodeSelection && selection.node.isBlock) {
    return createParagraphNear(state, view.dispatch)
  }
  // Keep range selections across unrelated sections, cells or list items intact.
  if (!(selection instanceof TextSelection) || (!$from.sameParent($to) && !siblingParagraphs($from, $to))) return true
  const type = $from.parent.type
  function apply(tr: Transaction) {
    view.dispatch(tr.scrollIntoView())
    return true
  }
  if (type === n.code_block) return apply(state.tr.insertText('\n'))
  if (type === n.table_header || type === n.table_cell) return apply(hardBreak(state))
  if (type === n.heading || type === n.root_heading) {
    return apply(state.tr.deleteSelection().split($from.pos, 1, [{ type: n.paragraph }]))
  }
  if (type !== n.paragraph) return false

  const text = inlineText($from.parent)
  if (!shift && selection.empty) {
    const converted = markdownTransaction(state, text)
    if (converted) {
      apply(converted)
      // Close the other side of this event after identity repairs have run so
      // immediate typing in the new paragraph is a separate undo step.
      view.dispatch(closeHistory(view.state.tr))
      return true
    }
  }
  const line = selection.empty ? blankLine(text, $from.parentOffset) : null
  if (!shift && !line) return apply(hardBreak(state))

  const inItem = $from.node(-1).type === n.list_item
  if (inItem && selection.empty && !text.trim() && $from.node(-1).childCount === 1) {
    return liftListItem(n.list_item)(state, tr => {
      const cursor = tr.selection.$from
      apply(clearBlankLine(tr, cursor.start(), cursor.end()))
    })
  }
  const tr = state.tr
  if (line) clearBlankLine(tr, $from.start() + line.from, $from.start() + line.to)
  else tr.deleteSelection()
  const after = inItem ? [{ type: n.list_item }, { type: n.paragraph }] : [{ type: n.paragraph }]
  return apply(tr.split(tr.selection.from, after.length, after).ensureMarks(state.storedMarks ?? $from.marks()))
}

// A physical keydown can have a matching beforeinput. Conversely, iOS can
// send beforeinput first and ProseMirror can then replay Enter as a synthetic
// keydown. Scope either acknowledgement to its editor and input sequence.
type EnterEvent = 'keydown' | 'beforeinput' | 'ime' | 'compositionend' | 'modified'
const pending = new WeakMap<EditorView, EnterEvent>()

export const editorInputPlugin = new Plugin({
  props: {
    handleKeyDown(view, event) {
      if (event.key !== 'Enter' || event.altKey || event.metaKey || event.ctrlKey || event.defaultPrevented ||
          event.isComposing || event.keyCode === 229 || view.composing || view.editable === false) return false
      if (event.target === null && pending.get(view) === 'beforeinput') {
        pending.delete(view)
        return true
      }
      if (!enter(view, event.shiftKey)) return false
      pending.set(view, 'keydown')
      return true
    },
    handleDOMEvents: {
      keydown(view, event) {
        const previous = pending.get(view)
        pending.delete(view)
        if (event.keyCode === 229 || (event.key === 'Enter' && (event.isComposing || view.composing || previous === 'compositionend'))) {
          pending.set(view, 'ime')
          // Let the IME receive the key without running the later Enter keymap.
          return true
        }
        if (event.key === 'Enter' && (event.altKey || event.metaKey || event.ctrlKey)) pending.set(view, 'modified')
        return false
      },
      compositionend(view) {
        // WebKit may report compositionend just before the confirming Enter.
        pending.set(view, 'compositionend')
        setTimeout(() => { if (pending.get(view) === 'compositionend') pending.delete(view) }, 0)
        return false
      },
      keyup(view) {
        // The iOS synthetic Enter can arrive after the native keyup.
        if (pending.get(view) !== 'beforeinput') pending.delete(view)
        return false
      },
      blur(view) {
        pending.delete(view)
        return false
      },
      beforeinput(view, event) {
        const previous = pending.get(view)
        if (event.inputType !== 'insertParagraph' && event.inputType !== 'insertLineBreak') {
          if (previous !== 'compositionend') pending.delete(view)
          return false
        }
        pending.delete(view)
        if (event.defaultPrevented || !event.cancelable || event.isComposing || view.composing || view.editable === false ||
            previous === 'ime' || previous === 'compositionend' || previous === 'modified') return false
        if (previous !== 'keydown' && !enter(view, event.inputType === 'insertLineBreak')) return false
        pending.set(view, 'beforeinput')
        event.preventDefault()
        return true
      },
    },
  },
})
