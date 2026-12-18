import { closeHistory } from 'prosemirror-history'
import { Plugin, PluginKey, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import { Decoration, DecorationSet } from 'prosemirror-view'
import { checkTableStructure, selectedTable, type CellSlot, type SelectedTable } from './tableModel.ts'

interface Feedback {
  kind: 'warning' | 'confirm'
  message: string
  hint?: string
}
interface Entry {
  pos: number
  feedback: Feedback
  offsets: number[]
}
interface Update { pos: number; entry?: Entry }
const key = new PluginKey<readonly Entry[]>('tableFeedback')
export function tableFeedback(state: EditorState): Feedback | null {
  const table = selectedTable(state)
  return key.getState(state)?.find(entry => entry.pos === table?.pos)?.feedback ?? null
}

export const clearTableFeedback: Command = (state, dispatch) => {
  const table = selectedTable(state)
  if (!table || !tableFeedback(state)) return false
  dispatch?.(state.tr.setMeta(key, { pos: table.pos } satisfies Update))
  return true
}

export function showTableFeedback(tr: Transaction, table: SelectedTable, feedback: Feedback, cells: CellSlot[]) {
  const offsets = cells.map(slot => table.offsets.get(slot)!)
  return tr.setMeta(key, { pos: table.pos, entry: { pos: table.pos, feedback, offsets } } satisfies Update)
}

export const tableFeedbackPlugin = new Plugin<readonly Entry[]>({
  key,
  state: {
    init: () => [],
    apply(tr, previous) {
      const update: Update | undefined = tr.getMeta(key)
      if (!update && !tr.docChanged && !tr.selectionSet) return previous
      const next: Entry[] = []
      for (const entry of previous) {
        const pos = tr.mapping.map(entry.pos, 1)
        if (update?.pos === pos || tr.doc.nodeAt(pos) !== tr.before.nodeAt(entry.pos)) continue
        if (entry.feedback.kind === 'confirm' && tr.selectionSet) continue
        next.push(pos === entry.pos ? entry : { ...entry, pos })
      }
      if (update?.entry) next.push(update.entry)
      return next
    },
  },
  filterTransaction(tr) {
    if (!tr.docChanged) return true
    try {
      checkTableStructure(tr.doc)
      return true
    } catch (error) {
      if (error instanceof RangeError) return false
      throw error
    }
  },
  appendTransaction(transactions, _before, after) {
    // Keep the following keystroke out of the structural command's undo event.
    return transactions.some(tr => tr.getMeta('ssdfTableEdit')) ? closeHistory(after.tr) : undefined
  },
  props: {
    decorations(state) {
      const marks: Decoration[] = []
      for (const entry of key.getState(state) ?? []) {
        if (entry.feedback.kind !== 'warning') continue
        for (const offset of entry.offsets) {
          const at = entry.pos + offset
          marks.push(Decoration.node(at, at + state.doc.nodeAt(at)!.nodeSize, { class: 'table-cell-warning' }))
        }
      }
      return DecorationSet.create(state.doc, marks)
    },
  },
})
