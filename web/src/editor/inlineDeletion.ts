import { Mark, type ResolvedPos } from 'prosemirror-model'
import { NodeSelection, Plugin, TextSelection } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { ReplaceStep } from 'prosemirror-transform'
import { schema } from './schema.ts'

const { code, text_key } = schema.marks

function survivingMarks(cursor: ResolvedPos, stored: readonly Mark[], removed: readonly Mark[]) {
  const neighbors = [cursor.nodeBefore, cursor.nodeAfter]
  // Wrappers have their own keys. Code is a leaf, identified by its text key,
  // so a different code leaf next to the deletion cannot keep it active.
  const leaf = text_key.isInSet(removed)
  const kept = stored.filter(mark => !mark.isInSet(removed) || neighbors.some(node =>
    node && mark.isInSet(node.marks) && (mark.type !== code || !leaf || leaf.isInSet(node.marks))))
  if (kept.length === stored.length) return stored

  // Let typing continue a compatible adjacent leaf with its own identity.
  // Otherwise explicitly override the cursor (e.g. beside an unrelated style).
  if ((neighbors[0] ?? neighbors[1])?.type === schema.nodes.empty_inline) return kept
  const inherited = cursor.marks()
  return Mark.sameSet(kept, text_key.removeFromSet(inherited)) ? null : kept
}

export const inlineDeletionPlugin = new Plugin<readonly Mark[]>({
  // Track only styles switched on at the caret. Marks carried by a split or
  // a partial deletion are not pending toggles, even at a mark boundary.
  state: {
    init: () => Mark.none,
    apply(tr, pending, before) {
      if (tr.docChanged || tr.selectionSet || !tr.storedMarks) return Mark.none
      if (!tr.storedMarksSet) return pending
      if (tr.getMeta('appendedTransaction')) return Mark.none
      const previous = before.storedMarks ?? before.selection.$from.marks()
      return tr.storedMarks.filter(mark => mark.type !== text_key && (mark.isInSet(pending) || !mark.isInSet(previous)))
    },
  },
  // Leave text deletion (including grapheme boundaries) to the browser and
  // PM. Both DOM deletion and TextSelection.replace can retain marksAcross.
  appendTransaction(transactions, _before, after) {
    const cursor = after.selection instanceof TextSelection && after.selection.$cursor
    if (!cursor || !after.storedMarks?.length) return
    const deletion = transactions.find(tr => tr.docChanged)
    if (!deletion || deletion.steps.length !== 1 || deletion.getMeta('composition') != null) return
    const step = deletion.steps[0]
    if (!(step instanceof ReplaceStep) || step.slice.size || step.from !== cursor.pos || step.from === step.to) return
    const $from = deletion.before.resolve(step.from)
    if (!$from.sameParent(deletion.before.resolve(step.to))) return
    const marks = survivingMarks(cursor, after.storedMarks, $from.parent.child($from.index()).marks)
    return marks !== after.storedMarks ? after.tr.setStoredMarks(marks) : undefined
  },
})

export function deleteInline(view: EditorView, backwards: boolean) {
  const { state } = view
  const cursor = state.selection instanceof TextSelection && state.selection.$cursor
  if (!cursor) return false
  const pending = inlineDeletionPlugin.getState(state)
  if (backwards && pending?.length && state.storedMarks) {
    view.dispatch(state.tr.setStoredMarks(state.storedMarks.filter(mark => !mark.isInSet(pending))))
    return true
  }
  if (cursor.textOffset) return false
  const atom = backwards ? cursor.nodeBefore : cursor.nodeAfter
  if (!atom) return false
  const from = backwards ? cursor.pos - atom.nodeSize : cursor.pos
  if (atom.type === schema.nodes.inline_image) {
    view.dispatch(state.tr.setSelection(NodeSelection.create(state.doc, from)).scrollIntoView())
    return true
  }
  if (atom.type !== schema.nodes.empty_inline) return false
  const tr = state.tr.delete(from, from + atom.nodeSize)
  const ruby = schema.marks.ruby
  const active = ruby?.isInSet(tr.selection.$from.marks())
  const marks = atom.marks.filter(mark => mark.type !== ruby || (active && mark.eq(active)))
  view.dispatch(tr.ensureMarks(marks).scrollIntoView())
  return true
}
