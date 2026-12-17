import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { EditorState } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import type { EditableBody } from '../reader/types.ts'
import { codeBlockView } from './codeBlock'
import { docToBody } from './adapter.ts'
import { EditorContextMenu } from './EditorContextMenu'
import { createEditorState } from './state.ts'
import { tableAxisActions } from './tableAxis.ts'
import { Toolbar } from './Toolbar.tsx'
import 'prosemirror-view/style/prosemirror.css'
import 'prosemirror-gapcursor/style/gapcursor.css'
import './codeBlock.css'
import './richtext.css'
import './tableHover.css'

const sessions = new Map<string, EditorState>()

export function forgetEditorSession(sessionId: string) {
  sessions.delete(sessionId)
}

interface Props {
  active?: boolean
  sessionId: string
  title: string
  children: ReactNode
  onAddBody: () => void
  initialBody: EditableBody | null
  onChange: (body: EditableBody) => void
}

export function RichTextEditor({ sessionId, active = true, initialBody, onChange, onAddBody, title, children }: Props) {
  const host = useRef<HTMLDivElement>(null)
  const current = useRef({ initialBody, onChange })
  const [editor, setEditor] = useState<{ state: EditorState; view: EditorView } | null>(null)
  useLayoutEffect(() => { current.current = { initialBody, onChange } }, [initialBody, onChange])
  const hasBody = !!initialBody
  useLayoutEffect(() => {
    if (!hasBody || !current.current.initialBody) {
      setEditor(null)
      return
    }
    const state = sessions.get(sessionId) ?? createEditorState(current.current.initialBody)
    sessions.set(sessionId, state)
    const view = new EditorView(host.current, {
      state, nodeViews: { code_block: codeBlockView },
      attributes: {
        class: 'reader-content richtext-body', role: 'textbox', 'aria-label': '本文', 'aria-multiline': 'true',
        'aria-description': '本文から移動するには、Esc の直後に Tab または Shift+Tab を押します。',
      },
      dispatchTransaction(this: EditorView, tr) {
        const view = this
        if (view.isDestroyed) return
        const previous = view.state
        const next = previous.apply(tr)
        view.updateState(next)
        if (sessions.get(sessionId) === previous) sessions.set(sessionId, next)
        setEditor({ view, state: next })
        if (previous.doc !== next.doc) current.current.onChange(docToBody(next.doc))
      },
    })
    setEditor({ view, state })
    return () => { view.destroy() }
  }, [sessionId, hasBody])

  return <div className="richtext-editor">
    <Toolbar state={editor?.state} view={editor?.view} title={title} settings={children}>
      {hasBody ? <div className="richtext-stage" ref={host} />
        : <div className="editor-empty"><p>本文はありません。</p>
            <button type="button" onClick={onAddBody}>本文を追加</button></div>}
    </Toolbar>
    <EditorContextMenu active={active} view={editor?.view} axisActions={tableAxisActions} />
  </div>
}
