import { useLayoutEffect } from 'react'
import { createPortal } from 'react-dom'
import { NodeSelection, type EditorState } from 'prosemirror-state'
import type { EditorView, NodeViewConstructor } from 'prosemirror-view'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { FormulaContent } from '../reader/DocumentContent.tsx'
import type { EditableBody } from '../reader/types.ts'
import { functionPositions } from './adapter.ts'
import { isRegion, readRegion } from './functionRegion.ts'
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

export const bodyFunctionView: NodeViewConstructor = (node, view, getPos) => {
  const dom = view.dom.ownerDocument.createElement(node.isInline ? 'span' : 'div')
  dom.className = 'function-value body-function'
  dom.contentEditable = 'false'
  dom.setAttribute('aria-label', node.attrs.name ?? (node.isInline ? 'インライン関数' : 'ブロック関数'))
  dom.title = [node.attrs.name, 'ダブルクリックで式を編集'].filter(Boolean).join(' · ')
  return {
    dom, ignoreMutation: () => true,
    stopEvent(event) {
      if (event.type === 'mousedown' && (event as MouseEvent).button === 0 && !view.composing) {
        const pos = getPos()
        if (pos === undefined || view.isDestroyed) return true
        event.preventDefault()
        view.dispatch(view.state.tr.setSelection(NodeSelection.create(view.state.doc, pos)))
        view.focus()
      }
      return event.type !== 'dblclick'
    },
  }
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
    const node = doc.nodeAt(pos)!
    const dom = view.nodeDOM(pos)
    if (!(dom instanceof HTMLElement && dom.classList.contains('function-value'))) return null
    if (!isRegion(node)) return createPortal(<FormulaContent evaluation={evaluation} cellKey={key} />, dom, key)
    const region = readRegion(node)
    if (region.outputs[0].key !== key) return null
    const Tag = node.isBlock ? 'div' : 'span'
    return createPortal(region.outputs.map(output => <Tag key={output.key} data-output-key={output.key} title={output.name}>
      <FormulaContent evaluation={evaluation} cellKey={output.key} block={node.isBlock} />
    </Tag>), dom, region.key)
  })
}
