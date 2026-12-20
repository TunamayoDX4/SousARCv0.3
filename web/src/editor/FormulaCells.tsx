import { useLayoutEffect } from 'react'
import { createPortal } from 'react-dom'
import type { EditorState } from 'prosemirror-state'
import type { EditorView, NodeViewConstructor } from 'prosemirror-view'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { FormulaContent } from '../reader/DocumentContent.tsx'
import type { EditableBody } from '../reader/types.ts'
import { functionPositions } from './adapter.ts'
import { displayedFunctions } from './functionClipboard.ts'

export const functionValueView: NodeViewConstructor = (_, view) => {
  const dom = view.dom.ownerDocument.createElement('span')
  dom.className = 'function-value'
  dom.contentEditable = 'false'
  dom.setAttribute('aria-label', '関数セル')
  dom.title = 'ダブルクリックで式を編集'
  // React owns the contents of this atom. They are never editor input.
  return { dom, ignoreMutation: () => true }
}

export function FormulaCells({ state: { doc }, view, body }: { state: EditorState; view: EditorView; body: EditableBody }) {
  const cells = functionPositions(doc)
  const evaluation = useFormulaResults(cells.size ? body : undefined)
  useLayoutEffect(() => {
    if (evaluation.results) displayedFunctions.set(view, { doc, results: evaluation.results })
    return () => { displayedFunctions.delete(view) }
  }, [view, doc, evaluation])
  if (view.isDestroyed || view.state.doc !== doc) return null
  return Array.from(cells, ([key, pos]) => {
    const dom = view.nodeDOM(pos)
    return dom instanceof HTMLElement && dom.classList.contains('function-value') ?
      createPortal(<FormulaContent evaluation={evaluation} cellKey={key} />, dom, key) : null
  })
}
