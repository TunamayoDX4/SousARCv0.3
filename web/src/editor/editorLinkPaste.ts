import { closeHistory } from 'prosemirror-history'
import { TextSelection, type Command, type Selection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { ResolvedLink } from '../reader/linkService.ts'
import { canInsertLinkLabel, insertLinkLabel, linkCommand, selectedLink } from './commands.ts'
import { schema } from './schema.ts'
import { markRanges } from './markRanges.ts'
import { tableRange } from './tableSelection.ts'

export type LinkPasteHandler = {
  matches: (selection: Selection) => boolean
  command: (link: ResolvedLink) => Command
}

function acceptsInlineLink(selection: Selection) {
  const { $from, $to } = selection
  return selection instanceof TextSelection &&
    $from.parent.type.allowsMarkType(schema.marks.link) && $to.parent.type.allowsMarkType(schema.marks.link) &&
    markRanges(selection, schema.marks.link).some(({ nodes }) => nodes.some(node => node.type !== schema.nodes.empty_inline))
}

const linkText = ({ href, label }: ResolvedLink) => linkCommand(href, label)
const linkCells = ({ href }: ResolvedLink) => linkCommand(href)
const handlers: LinkPasteHandler[] = [
  {
    matches: selection => {
      const rectangle = tableRange(selection)
      // Menu paste tries link formatting before the normal paste handlers. A
      // rectangle with formulas needs the same replacement prompt as Ctrl+V.
      return !!rectangle && !rectangle.area.rect.partial.length &&
        !rectangle.area.rect.cells.some(slot => slot.cell.type === schema.nodes.function_cell)
    },
    command: linkCells,
  },
  {
    matches: selection => !tableRange(selection) && !selection.empty && acceptsInlineLink(selection),
    command: linkText,
  },
  {
    matches: canInsertLinkLabel,
    command: linkText,
  },
]

export function linkPasteHandler(selection: Selection) {
  return handlers.find(handler => handler.matches(selection))
}

function dispatchLinkChange(view: EditorView, tr: Transaction, paste = false) {
  if (!tr.docChanged) return
  if (paste) tr.setMeta('paste', true).setMeta('uiEvent', 'paste')
  view.dispatch(closeHistory(tr).scrollIntoView())
  if (!view.isDestroyed) view.dispatch(closeHistory(view.state.tr))
}

export function applyLinkPaste(view: EditorView, handler: LinkPasteHandler, link: ResolvedLink) {
  handler.command(link)(view.state, tr => dispatchLinkChange(view, tr, true))
}

export function pasteUnlinkedLabel(view: EditorView, text: string) {
  if (canInsertLinkLabel(view.state.selection)) dispatchLinkChange(view, insertLinkLabel(view.state, text, null), true)
}

export function applyPickedLink(view: EditorView, link: ResolvedLink): boolean {
  if (view.isDestroyed) return false
  const { state } = view
  const { selection } = state
  const dispatch = (tr: Transaction) => dispatchLinkChange(view, tr)

  // Toolbar formatting includes all painted cells, even a partially intersecting merged cell.
  if (tableRange(selection)) return linkCells(link)(state, dispatch)
  if (selection instanceof TextSelection && selection.empty) {
    const existing = selectedLink(state)
    // Match the toolbar's edit/remove state, including one-character links and the repair cursor.
    if (existing) {
      return existing.mark.attrs.href === link.href || linkCommand(link.href)(state, dispatch)
    }
  }
  const handler = linkPasteHandler(selection)
  return handler ? handler.command(link)(state, dispatch) : linkCommand(link.href)(state, dispatch)
}
