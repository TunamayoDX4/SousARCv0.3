import { useLayoutEffect, useRef, useState } from 'react'
import type { EditorState } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import type { EditableBody } from '../reader/types.ts'
import { codeBlockView } from './codeBlock'
import { docToBody } from './adapter.ts'
import { createEditorState } from './state.ts'
import { Toolbar } from './Toolbar.tsx'
import 'prosemirror-view/style/prosemirror.css'
import './codeBlock.css'
import './richtext.css'

const sessions = new Map<string, EditorState>()

export function forgetEditorSession(sessionId: string) {
  sessions.delete(sessionId)
}

interface Props {
  sessionId: string
  initialBody: EditableBody
  onChange: (body: EditableBody) => void
}

export function RichTextEditor({ sessionId, initialBody, onChange }: Props) {
  const host = useRef<HTMLDivElement>(null)
  const current = useRef({ initialBody, onChange })
  const [editor, setEditor] = useState<{ state: EditorState; view: EditorView } | null>(null)
  useLayoutEffect(() => { current.current = { initialBody, onChange } }, [initialBody, onChange])
  useLayoutEffect(() => {
    const state = sessions.get(sessionId) ?? createEditorState(current.current.initialBody)
    sessions.set(sessionId, state)
    const view = new EditorView(host.current, {
      state, nodeViews: { code_block: codeBlockView },
      attributes: { class: 'reader-content richtext-body', role: 'textbox', 'aria-label': '本文', 'aria-multiline': 'true' },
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
  }, [sessionId])

  return <div className="richtext-editor">
    {editor && <Toolbar key={sessionId} state={editor.state} view={editor.view} />}
    <div className="richtext-stage" ref={host} />
  </div>
}
