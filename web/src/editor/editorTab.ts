import { GapCursor } from 'prosemirror-gapcursor'
import { liftListItem } from 'prosemirror-schema-list'
import { Plugin, type Command } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { dispatchBlockChange } from './blockDeletion.ts'
import { isList } from './listTree.ts'
import { schema } from './schema.ts'
import { nextCell } from './tableCommands.ts'
import { enclosingTable, selectedTable } from './tableModel.ts'

const exitWindowMs = 2000
const previousCell = nextCell(-1)
const followingCell = nextCell(1)
const outdent = liftListItem(schema.nodes.list_item)

const indent: Command = (state, dispatch) => {
  const { $from, $to } = state.selection
  const range = $from.blockRange($to, isList)
  if (!range?.startIndex) return false
  // sinkListItem assumes an existing child list has a last item. SSDF allows
  // empty lists. Append a list and let listTreePlugin join matching neighbors.
  dispatch?.(state.tr.wrap(range, [{ type: schema.nodes.list_item }, { type: range.parent.type }]).join(range.start))
  return true
}

interface TabInput {
  exit?: { expiresAt: number; tab?: KeyboardEvent }
  composingKey?: KeyboardEvent
}

const inputs = new WeakMap<EditorView, TabInput>()

function clearExit(view: EditorView) {
  const input = inputs.get(view)
  if (input) input.exit = undefined
  return false
}

function isModified(event: KeyboardEvent) {
  return event.ctrlKey || event.metaKey || event.altKey
}

export const editorTabPlugin = new Plugin({
  view(view) {
    const input: TabInput = {}
    inputs.set(view, input)
    const document = view.dom.ownerDocument
    const listeners = new AbortController()
    const options = { capture: true, signal: listeners.signal }
    view.dom.addEventListener('keydown', event => {
      // ProseMirror may finish composing before calling handleKeyDown.
      input.composingKey = view.composing ? event : undefined
      const exit = input.exit
      if (!exit) return
      if (view.composing || event.isComposing || event.keyCode === 229 || isModified(event)) {
        input.exit = undefined
      } else if (!exit.tab && event.key === 'Tab') {
        // Tie the exit to this keydown before ProseMirror filters it.
        exit.tab = event
      } else if (event.key !== 'Shift' && !(event.key === 'Escape' && event.repeat)) {
        input.exit = undefined
      }
    }, options)
    const cancel = () => clearExit(view)
    document.addEventListener('pointerdown', cancel, options)
    document.defaultView?.addEventListener('blur', cancel, { signal: listeners.signal })
    return { destroy() { listeners.abort(); inputs.delete(view) } }
  },
  props: {
    handleDOMEvents: {
      beforeinput: clearExit,
      blur: clearExit,
      compositionstart: clearExit,
    },
    handleKeyDown(view, event) {
      if (event.key !== 'Tab' && event.key !== 'Escape') return false
      const input = inputs.get(view)
      if (!view.editable || view.composing || input?.composingKey === event || event.isComposing ||
          event.keyCode === 229 || event.defaultPrevented || isModified(event)) return false

      if (event.key === 'Escape') {
        if (input && !event.repeat) input.exit = { expiresAt: Date.now() + exitWindowMs }
        return false
      }

      const exit = input?.exit
      clearExit(view)
      if (exit?.tab === event && Date.now() <= exit.expiresAt) return false

      const { state, dispatch } = view
      const { selection } = state
      if (selection instanceof GapCursor) return true
      if (selectedTable(state)) {
        const move = event.shiftKey ? previousCell : followingCell
        move(state, dispatch)
      } else if (!enclosingTable(selection.$head) && !enclosingTable(selection.$anchor)) {
        const changeDepth = event.shiftKey ? outdent : indent
        changeDepth(state, tr => dispatchBlockChange(view, tr))
      }
      return true
    },
  },
})
