import { useLayoutEffect, useRef, useState } from 'react'
import type { ClipboardEvent, DragEvent } from 'react'
import type { DocumentTarget } from '../documents/types.ts'
import DocumentContent from '../documents/DocumentContent.tsx'
import { useDocumentSource } from '../documents/useDocumentSource.ts'
import { insertPlainText } from './plainText.ts'
import '../../style/DocumentEditor.css'

const formatGroups = [
  { name: '文字装飾', tools: [['B', '太字'], ['傍点', '強調']] },
  { name: 'ブロックと参照', tools: [['•', '箇条書き'], ['1.', '番号付きリスト'], ['❞', '引用'], ['▦', '表'], ['↗', 'リンク']] },
  { name: '編集履歴', tools: [['↶', '取り消し'], ['↷', 'やり直し']] },
]

function DocumentEditor({ target, path, revision }: { target: DocumentTarget; path: string; revision: number }) {
  const { source, retry } = useDocumentSource(path, revision)
  const [fields, setFields] = useState({ title: target.title, tags: '', summary: '' })
  const [dirty, setDirty] = useState(false)
  const stage = useRef<HTMLDivElement>(null)
  const body = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    if (!source.document || dirty || !stage.current || !body.current) return
    // React owns the hidden stage, but never the editable host's descendants.
    // Clone only on first load, pristine source updates, or explicit reset.
    body.current.replaceChildren(...Array.from(stage.current.childNodes, (node) => node.cloneNode(true)))
    setFields({ title: source.document['doc-root'].heading.title, tags: '', summary: '' })
  }, [source.document, dirty])

  function updateField(field: keyof typeof fields, value: string) {
    setFields((previous) => ({ ...previous, [field]: value }))
    setDirty(true)
  }

  function paste(event: ClipboardEvent<HTMLDivElement>) {
    event.preventDefault()
    const text = event.clipboardData.getData('text/plain')
    insertPlainText(event.currentTarget, text)
    if (text) setDirty(true)
  }

  function drop(event: DragEvent<HTMLDivElement>) {
    event.preventDefault()
    const text = event.dataTransfer.getData('text/plain')
    if (!text) return
    event.currentTarget.focus()
    insertPlainText(event.currentTarget, text)
    setDirty(true)
  }

  return (
    <form className="document-editor document-theme" aria-label={`${target.title}の仮編集`}
      onSubmit={(event) => event.preventDefault()}>
      <header className="editor-header">
        <span className="editor-mode-label">文書の編集</span>
        <label className="editor-title-field">
          <span className="editor-field-label">タイトル</span>
          <input type="text" aria-label="文書タイトル" value={fields.title} disabled={!source.document}
            onChange={(event) => updateField('title', event.target.value)} />
        </label>
      </header>
      <details className="editor-information">
        <summary>文書情報</summary>
        <div className="editor-information-fields">
          <label>文書ID<input type="text" value={target.id} readOnly /></label>
          <label>タグ<input type="text" value={fields.tags} placeholder="タグを入力"
            disabled={!source.document} onChange={(event) => updateField('tags', event.target.value)} /></label>
          <label className="editor-summary-field">概要<textarea rows={2} value={fields.summary} placeholder="概要を入力"
            disabled={!source.document} onChange={(event) => updateField('summary', event.target.value)} /></label>
        </div>
      </details>
      <div className="editor-toolbar" role="toolbar" aria-label="書式">
        <select aria-label="段落スタイル" disabled><option>標準</option><option>見出し</option></select>
        {formatGroups.map((group) => (
          <div className="editor-tool-group" key={group.name} role="group" aria-label={group.name}>
            {group.tools.map(([label, name]) => (
              <span className="tooltip-trigger" key={name} data-tooltip={`${name}（デザイン表示）`} data-tooltip-side="top">
                <button type="button" aria-label={name} disabled>{label}</button>
              </span>
            ))}
          </div>
        ))}
      </div>
      {source.status !== 'ready' && (
        <div className="editor-source-status">
          {source.status === 'loading' ? <p role="status">読み込み中…</p> : (
            <>
              <p role="alert">本文を読み込めませんでした。{source.message}</p>
              <button type="button" className="ui-button" onClick={retry}>本文を再試行</button>
            </>
          )}
        </div>
      )}
      {source.document && (
        <>
          <div hidden aria-hidden="true" ref={stage}>
            <DocumentContent document={source.document} showRootHeading={false} />
          </div>
          <div className="editor-body" ref={body} contentEditable role="textbox" aria-label="本文の仮編集"
            aria-multiline="true" spellCheck={false} onInput={() => setDirty(true)}
            onPaste={paste} onDragOver={(event) => event.preventDefault()} onDrop={drop} />
        </>
      )}
      <footer className="editor-actions">
        <div className="editor-draft-note">
          <span>保存なしのモック</span>
          {dirty && <span className="editor-dirty-mark">仮編集中</span>}
        </div>
        <div className="editor-action-buttons">
          <button type="button" className="ui-button" disabled={!dirty || !source.document}
            onClick={() => setDirty(false)}>元に戻す</button>
          <span className="tooltip-trigger" data-tooltip="このモックでは保存できません" data-tooltip-side="top">
            <button type="button" className="ui-button editor-save" disabled>保存</button>
          </span>
        </div>
      </footer>
    </form>
  )
}

export default DocumentEditor
