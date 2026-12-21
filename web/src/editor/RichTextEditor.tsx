import type { OpenDocumentLink } from '../reader/documentLink.ts'
import { referenceBlockView, ReferenceBlocks } from './ReferenceBlocks.tsx'
import { ReferenceDialog } from './ReferenceDialog.tsx'
import { selectedReference, type ReferenceAction, type ReferenceRequest } from './referenceActions.ts'
import { sourceAnchor } from './referenceTargets.ts'
import type { AnchorRequest } from '../reader/tabs.ts'
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { EditorState } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import { TableSettingsWindow } from '../reader/TableDetailsWindow.tsx'
import type { EditableBody } from '../reader/types.ts'
import { dispatchBlockChange } from './blockDeletion.ts'
import { FormatDialog } from './FormatDialog'
import { FormulaCells, functionValueView } from './FormulaCells.tsx'
import { FormulaDialog } from './FormulaDialog.tsx'
import { functionTarget, type FunctionRequest } from './functionCells.ts'
import { confirmFunctionLoss } from './functionClipboard.ts'
import { cellStartSelection } from './tableCellContent.ts'
import type { FormatRequest } from './formatActions.ts'
import { sameClipboardTarget } from './editorClipboard.ts'
import { revealEditorAnchor } from './blockFrames.ts'
import { codeBlockView } from './codeBlock'
import { docToBody } from './adapter.ts'
import { applyTableDetails, otherTableIds, readTableDetails, type TableSettingsRequest } from './editorMenuTarget.ts'
import { EditorContextMenu, type HeadingLinkActions } from './EditorContextMenu'
import { scrollEditorAnchor } from './editorAnchors.ts'
import { ImageEditDialog } from './ImageEditDialog.tsx'
import type { ImageRequest } from './imageActions.ts'
import { imageBlockView, inlineImageView, trackDeletedImages } from './imageBlock.ts'
import type { LinkPickerContext } from './linkPicker.ts'
import { createEditorState } from './state.ts'
import { tableAxisActions } from './tableAxis.ts'
import { Toolbar } from './Toolbar.tsx'
import 'prosemirror-view/style/prosemirror.css'
import 'prosemirror-gapcursor/style/gapcursor.css'
import './codeBlock.css'
import './inlineFormats.css'
import './blockFrames.css'
import './richtext.css'
import './tableHover.css'

const sessions = new Map<string, EditorState>()

export function forgetEditorSession(sessionId: string) {
  sessions.delete(sessionId)
}

interface Props {
  active?: boolean
  anchorRequest?: AnchorRequest
  onAnchorHandled?: () => void
  headingLinks?: HeadingLinkActions
  linkContext?: LinkPickerContext
  documentKey?: string
  onDocumentLink?: OpenDocumentLink
  sessionId: string
  title: string
  children: ReactNode
  onAddBody: () => void
  initialBody: EditableBody | null
  onChange: (body: EditableBody, undoFirstExport: boolean) => void
}

export function RichTextEditor({ sessionId, active = true, anchorRequest, onAnchorHandled, headingLinks, linkContext,
  initialBody, onChange, onAddBody, title, children, documentKey, onDocumentLink }: Props) {
  const host = useRef<HTMLDivElement>(null)
  const current = useRef({ initialBody, onChange })
  const [editor, setEditor] = useState<{ state: EditorState; view: EditorView; body: EditableBody } | null>(null)
  const handledAnchor = useRef<Props['anchorRequest']>(undefined)
  const [anchorMissing, setAnchorMissing] = useState(false)
  const [reference, setReference] = useState<ReferenceRequest | null>(null)
  const [refresh, setRefresh] = useState(0)
  const [formula, setFormula] = useState<FunctionRequest | null>(null)
  useLayoutEffect(() => { current.current = { initialBody, onChange } }, [initialBody, onChange])
  const hasBody = !!initialBody
  useLayoutEffect(() => {
    if (!hasBody || !current.current.initialBody) {
      setEditor(null)
      return
    }
    const cached = sessions.get(sessionId)
    const state = cached ?? createEditorState(current.current.initialBody)
    let body = cached ? docToBody(state.doc) : current.current.initialBody
    sessions.set(sessionId, state)
    const owner = host.current?.ownerDocument.defaultView
    if (owner) trackDeletedImages(owner)
    const view = new EditorView(host.current, {
      state, nodeViews: { code_block: codeBlockView, image: imageBlockView, inline_image: inlineImageView,
        block_reference: referenceBlockView, function_value: functionValueView },
      handleDOMEvents: {
        dblclick(view, event) {
          const cell = (event.target as Element)?.closest?.('td.function-cell')
          if (!cell || !view.editable || view.composing) return false
          event.preventDefault()
          const selection = cellStartSelection(view.state.doc, view.posAtDOM(cell, 0) - 1)
          if (!view.state.selection.eq(selection)) view.dispatch(view.state.tr.setSelection(selection))
          setFormula(functionTarget(view.state))
          return true
        },
      },
      handleKeyDown(view, event) {
        if (!view.editable || view.composing || event.isComposing || event.keyCode === 229 || event.key !== 'Enter' ||
            event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return false
        if (selectedReference(view.state)) {
          setReference({ state: view.state, action: 'edit' })
          return true
        }
        const target = functionTarget(view.state)
        if (target?.source === undefined) return false
        setFormula(target)
        return true
      },
      attributes: {
        class: 'reader-content richtext-body', role: 'textbox', 'aria-label': '本文', 'aria-multiline': 'true',
        'aria-description': '本文から移動するには、Esc の直後に Tab または Shift+Tab を押します。',
      },
      dispatchTransaction(this: EditorView, tr) {
        const view = this
        if (view.isDestroyed || !confirmFunctionLoss(view, tr)) return
        const previous = view.state
        const next = previous.apply(tr)
        view.updateState(next)
        if (sessions.get(sessionId) === previous) sessions.set(sessionId, next)
        const changed = previous.doc !== next.doc
        if (changed) body = docToBody(next.doc)
        setEditor({ view, state: next, body })
        if (changed) current.current.onChange(body, !!previous.doc.attrs.metadata?.exports && !body.metadata?.exports)
      },
    })
    setEditor({ view, state, body })
    return () => { view.destroy() }
  }, [sessionId, hasBody])

  const view = editor?.view
  const [format, setFormat] = useState<FormatRequest | null>(null)
  const [image, setImage] = useState<ImageRequest | null>(null)
  const [tableSettings, setTableSettings] = useState<TableSettingsRequest | null>(null)
  const currentTableSettings = tableSettings && view && active && sameClipboardTarget(view, tableSettings.state) ? tableSettings : null
  const currentFormat = format && view && active && sameClipboardTarget(view, format.state) ? format : null
  const currentReference = reference && view && active && sameClipboardTarget(view, reference.state) ? reference : null
  const selected = editor && selectedReference(editor.state)
  const sourceKey = selected?.ref.document ?? documentKey
  function onReference(action: ReferenceAction) {
    if (!view || view.isDestroyed || !active || !view.editable || view.composing || view.state !== editor?.state) return
    if (action === 'open') {
      if (selected && sourceKey) onDocumentLink?.(sourceKey, sourceAnchor(selected.ref))
    } else if (action === 'refresh') {
      setRefresh(n => n + 1)
      view.focus()
    } else setReference({ state: view.state, action })
  }
  const currentFormula = formula && view && active && sameClipboardTarget(view, formula.state) ? formula : null
  const currentImage = image && view && active && sameClipboardTarget(view, image.state) ? image : null
  const restoreSelection = useRef(false)
  useLayoutEffect(() => {
    if (reference && !currentReference) setReference(null)
    if (format && !currentFormat) setFormat(null)
    if (formula && !currentFormula) setFormula(null)
    if (image && !currentImage) setImage(null)
    if (tableSettings && !currentTableSettings) setTableSettings(null)
    const dialogOpen = !!(currentReference || currentFormat || currentFormula || currentImage || currentTableSettings)
    if (restoreSelection.current && !dialogOpen && active && view && !view.isDestroyed) view.focus()
    restoreSelection.current = dialogOpen
  }, [active, reference, currentReference, format, currentFormat, formula, currentFormula, image, currentImage, tableSettings, currentTableSettings, view])

  useLayoutEffect(() => {
    const surface = hasBody ? view?.dom : host.current
    if (!active || !anchorRequest || handledAnchor.current === anchorRequest || !surface || view?.isDestroyed) return
    const follow = () => {
      if (view) revealEditorAnchor(view, anchorRequest.anchor, anchorRequest.bodySearch)
      const result = scrollEditorAnchor(surface, anchorRequest.anchor)
      if (result === 'hidden') return false
      handledAnchor.current = anchorRequest
      setAnchorMissing(result === 'missing')
      onAnchorHandled?.()
      return true
    }
    if (follow()) return
    // A pane can finish loading before its layout becomes visible.
    const observer = new ResizeObserver(() => { if (follow()) observer.disconnect() })
    observer.observe(surface)
    return () => observer.disconnect()
  }, [active, anchorRequest, hasBody, onAnchorHandled, view])

  function clearMissingAnchor() {
    if (anchorMissing) setAnchorMissing(false)
  }

  return <div className="richtext-editor" onKeyDownCapture={clearMissingAnchor} onPointerDownCapture={clearMissingAnchor}>
    <Toolbar state={editor?.state} view={view} title={title} settings={children} active={active}
      onReference={onReference} canOpenSource={!!sourceKey && !!onDocumentLink}
      openFormat={setFormat} openImage={setImage} openFormula={setFormula} linkContext={linkContext} revealBody={active && !!anchorRequest}>
      {hasBody ? <div className="richtext-stage" ref={host} />
        : <div className="editor-empty" ref={host}><p>本文はありません。</p>
            <button type="button" onClick={onAddBody}>本文を追加</button></div>}
    </Toolbar>
    {editor && <ReferenceBlocks {...editor} documentKey={documentKey} refresh={refresh} onDocumentLink={onDocumentLink} />}
    {currentReference && editor && view && <ReferenceDialog request={currentReference} body={editor.body}
      documentKey={documentKey} context={linkContext} close={() => setReference(null)}
      apply={tr => {
        if (active && sameClipboardTarget(view, currentReference.state) && view.editable && !view.composing) {
          dispatchBlockChange(view, tr)
        }
        setReference(null)
      }} />}
    {editor && <FormulaCells {...editor} />}
    {currentFormula && view && <FormulaDialog request={currentFormula} close={() => setFormula(null)}
      apply={command => {
        if (active && sameClipboardTarget(view, currentFormula.state) && view.editable && !view.composing) {
          command(view.state, view.dispatch, view)
        }
        setFormula(null)
      }} />}
    {currentFormat && view && <FormatDialog request={currentFormat} close={() => setFormat(null)}
      apply={command => {
        if (sameClipboardTarget(view, currentFormat.state)) command(view.state, view.dispatch, view)
        setFormat(null)
      }} />}
    {currentImage && view && <ImageEditDialog request={currentImage} close={() => setImage(null)}
      apply={command => {
        if (active && sameClipboardTarget(view, currentImage.state) && view.editable && !view.composing) {
          command(view.state, tr => dispatchBlockChange(view, tr), view)
        }
        setImage(null)
      }} />}
    {currentTableSettings && view && <TableSettingsWindow initial={readTableDetails(currentTableSettings.table.node)}
      otherIds={otherTableIds(currentTableSettings.state.doc, currentTableSettings.table.pos)}
      close={() => setTableSettings(null)} apply={details => {
        if (active && sameClipboardTarget(view, currentTableSettings.state) && view.editable && !view.composing) {
          applyTableDetails(view.state, currentTableSettings.table, details, view.dispatch)
        }
        setTableSettings(null)
      }} />}
    <EditorContextMenu openFormat={setFormat} openImage={setImage} openTableSettings={setTableSettings} active={active} view={view}
      axisActions={tableAxisActions} headingLinks={headingLinks} />
    {active && anchorMissing && <div className="editor-clipboard-notice" role="status">リンク先の見出し・表・参照が編集中の本文に見つかりません。</div>}
  </div>
}
