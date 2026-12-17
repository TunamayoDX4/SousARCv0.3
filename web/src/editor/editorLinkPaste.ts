import { closeHistory } from 'prosemirror-history'
import { TextSelection, type Command, type Selection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { ResolvedLink } from '../reader/linkService.ts'
import { canInsertLinkLabel, insertLinkLabel, linkCommand } from './commands.ts'
import { schema } from './schema.ts'
import { TableRangeSelection } from './tableSelection.ts'

export type LinkPasteHandler = {
  matches: (selection: Selection) => boolean
  command: (link: ResolvedLink) => Command
}

function acceptsInlineLink(selection: Selection) {
  const { $from, $to } = selection
  return selection instanceof TextSelection &&
    $from.parent.type.allowsMarkType(schema.marks.link) && $to.parent.type.allowsMarkType(schema.marks.link)
}

const linkText = ({ href, label }: ResolvedLink) => linkCommand(href, label)
const handlers: LinkPasteHandler[] = [
  {
    matches: selection => selection instanceof TableRangeSelection && !selection.area.rect.partial.length,
    command: ({ href }) => linkCommand(href),
  },
  {
    matches: selection => !selection.empty && acceptsInlineLink(selection),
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

function dispatchPaste(view: EditorView, tr: Transaction) {
  if (!tr.docChanged) return
  view.dispatch(closeHistory(tr).setMeta('paste', true).setMeta('uiEvent', 'paste').scrollIntoView())
  if (!view.isDestroyed) view.dispatch(closeHistory(view.state.tr))
}

export function applyLinkPaste(view: EditorView, handler: LinkPasteHandler, link: ResolvedLink) {
  handler.command(link)(view.state, tr => dispatchPaste(view, tr))
}

export function pasteUnlinkedLabel(view: EditorView, text: string) {
  if (canInsertLinkLabel(view.state.selection)) dispatchPaste(view, insertLinkLabel(view.state, text, null))
}
