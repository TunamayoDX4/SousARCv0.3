import { useEffect, useState } from 'react'
import type { DocumentEditor, EditorProps } from './DocumentEditor'

export function EditorTab(props: EditorProps) {
  const [Editor, setEditor] = useState<typeof DocumentEditor>()
  const [attempt, setAttempt] = useState(0)
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    let current = true
    void import('./DocumentEditor').then(
      module => { if (current) setEditor(() => module.DocumentEditor) },
      () => { if (current) setFailed(true) },
    )
    return () => { current = false }
  }, [attempt])
  if (Editor) return <Editor {...props} />
  return failed ? <div className="reader-status">
    <p role="alert">編集画面を読み込めませんでした。</p>
    <button type="button" onClick={() => { setFailed(false); setAttempt(value => value + 1) }}>再試行</button>
    <button type="button" onClick={props.onExit}>閲覧に戻る</button>
  </div> : <p className="reader-status" role="status">編集画面を読み込み中…</p>
}
