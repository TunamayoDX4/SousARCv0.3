import { createPortal } from 'react-dom'
import { NodeSelection, type EditorState } from 'prosemirror-state'
import type { EditorView, NodeViewConstructor } from 'prosemirror-view'
import type { OpenDocumentLink } from '../reader/documentLink.ts'
import type { EditableBody } from '../reader/types.ts'
import { ReferenceProvider, ReferenceView } from '../references/ReferenceView.tsx'
import { referencePositions } from './adapter.ts'
import { referenceLabels } from './referenceTargets.ts'

export const referenceBlockView: NodeViewConstructor = (node, view, getPos) => {
  const dom = view.dom.ownerDocument.createElement('div')
  dom.className = 'editor-reference'
  dom.contentEditable = 'false'
  function select() {
    const pos = getPos()
    if (pos == null || view.isDestroyed || view.composing || !view.state.doc.nodeAt(pos)?.eq(node)) return
    view.dispatch(view.state.tr.setSelection(NodeSelection.create(view.state.doc, pos)))
    view.focus()
  }
  const label = view.dom.ownerDocument.createElement('button')
  label.type = 'button'
  label.className = 'editor-reference-select'
  label.textContent = referenceLabels[node.attrs.ref.kind as keyof typeof referenceLabels] + 'を選択'
  label.onclick = select
  dom.append(label)
  return {
    dom, ignoreMutation: () => true,
    stopEvent(event) {
      // Let links and disclosure controls operate without starting table/cell edits.
      if (event.type === 'mousedown' && (event as MouseEvent).button === 0 && event.target instanceof Element &&
          !event.target.closest('button, a, summary, input, select, textarea')) {
        event.preventDefault()
        select()
      }
      return true
    },
  }
}

export function ReferenceBlocks({ state: { doc }, view, body, documentKey, refresh, onDocumentLink }: {
  state: EditorState; view: EditorView; body: EditableBody; documentKey?: string; refresh: number; onDocumentLink?: OpenDocumentLink
}) {
  if (view.isDestroyed || view.state.doc !== doc) return null
  const positions = referencePositions(doc)
  if (!positions.size) return null
  return <ReferenceProvider draft body={body} documentKey={documentKey} refresh={refresh} onDocumentLink={onDocumentLink}>
    {Array.from(positions, ([key, pos]) => {
      const dom = view.nodeDOM(pos)
      return dom instanceof HTMLElement && dom.classList.contains('editor-reference')
        ? createPortal(<ReferenceView node={{ type: 'block_reference', key, ref: doc.nodeAt(pos)!.attrs.ref }} />, dom, key)
        : null
    })}
  </ReferenceProvider>
}
