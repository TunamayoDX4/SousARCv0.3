import { NodeSelection, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { AnchorRequest } from '../reader/tabs.ts'
import { revealEditorAnchor } from './blockFrames.ts'
import { ownsOutput } from './functionRegion.ts'
import { cellStartSelection } from './tableCellContent.ts'
import { readAnchor } from '../reader/documentLink.ts'

export function editorHeadingAnchor(root: HTMLElement, element: Element): string | null {
  const heading = element.closest(':is(h1, h2, h3, h4, h5, h6).reader-heading')
  const section = heading?.parentElement
  if (!section?.matches('section.reader-section[data-anchor]') || !root.contains(section)) return null
  return readAnchor('#' + section.getAttribute('data-anchor'))
}

export function scrollEditorAnchor(surface: HTMLElement, anchor: string, original?: Node | null,
  kind?: AnchorRequest['target']): 'hidden' | 'missing' | 'scrolled' {
  if (!surface.isConnected || !surface.getClientRects().length) return 'hidden'
  const value = readAnchor('#' + anchor)
  if (!value) return 'missing'
  // Prefer the authored node found in the editor state, including source
  // paragraphs and cells whose keys are not exposed in the editor DOM.
  const target = original && original instanceof HTMLElement && surface.contains(original) ? original
    : surface.querySelector(kind === 'insertion'
      ? `.editor-reference > .reference-view[data-anchor="${value}"]`
      : `:is(section.reader-section, .reader-table)[data-anchor="${value}"]:not(.editor-reference *)`)
  if (!target) return 'missing'
  if (target.getClientRects?.().length === 0) return 'hidden'
  target.scrollIntoView({ block: 'start', inline: 'nearest' })
  return 'scrolled'
}

export function followEditorAnchor(surface: HTMLElement, view: EditorView | undefined,
  request: AnchorRequest): ReturnType<typeof scrollEditorAnchor> {
  if (!surface.isConnected || !surface.getClientRects().length) return 'hidden'
  if (!view || view.isDestroyed) return 'missing'
  const pos = revealEditorAnchor(view, request.anchor, request.bodySearch, request.target)
  if (pos === undefined) return 'missing'
  return scrollEditorAnchor(surface, request.anchor, view.nodeDOM(pos), request.target)
}

// Select the original authored reference or function cell. Rendered reference
// results can have generated keys, so locating nodes in the view DOM alone
// cannot identify an editable position.
type Inspection = NonNullable<AnchorRequest['inspection']>

export function inspectionPosition(state: EditorState, anchor: string, target: Inspection) {
  if (!readAnchor('#' + anchor) || !readAnchor('#' + target.key)) return
  let position: number | undefined
  state.doc.descendants((node, pos) => {
    if (position !== undefined) return false
    const sameKey = node.attrs.key === target.key
    const matches = target.kind === 'formula'
      ? (sameKey && node.type.name === 'function_cell') || ownsOutput(node, target.key)
      : sameKey && ['block_reference', 'inline_reference'].includes(node.type.name) && node.attrs.ref?.kind === target.kind
    if (!matches) return true
    const resolved = state.doc.resolve(pos)
    for (let depth = resolved.depth; depth > 0; depth--) {
      const parent = resolved.node(depth)
      if (parent.type.name === 'section' || parent.type.name === 'root_section') {
        if (parent.attrs.anchor === anchor) position = pos
        break
      }
    }
    return false
  })
  return position
}

export function selectInspectionAnchor(view: EditorView, anchor: string, target: Inspection): ReturnType<typeof scrollEditorAnchor> {
  if (!view.dom.isConnected || !view.dom.getClientRects().length) return 'hidden'
  const position = inspectionPosition(view.state, anchor, target)
  if (position === undefined) return 'missing'
  // Opening the containing section also reveals frames within it, including
  // those enclosing a table with the target function cell.
  revealEditorAnchor(view, anchor, true)
  const element = view.nodeDOM(position)
  if (!(element instanceof HTMLElement)) return 'missing'
  if (!element.getClientRects().length) return 'hidden'
  const selection = view.state.doc.nodeAt(position)?.type.name === 'function_cell'
    ? cellStartSelection(view.state.doc, position) : NodeSelection.create(view.state.doc, position)
  view.dispatch(view.state.tr.setSelection(selection).setMeta('addToHistory', false))
  view.focus()
  element.scrollIntoView({ block: 'center', inline: 'nearest' })
  return 'scrolled'
}
