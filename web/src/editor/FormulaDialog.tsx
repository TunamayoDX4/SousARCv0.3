import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { Command } from 'prosemirror-state'
import { dataPoint, locationLabel } from '../functions/references.ts'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { problemRange, tablesIn } from '../functions/values.ts'
import { FormulaContent, renderInline } from '../reader/DocumentContent.tsx'
import { ReferenceView } from '../references/ReferenceView.tsx'
import { FormulaPicker } from './FormulaPicker.tsx'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { docToBody, readInline } from './adapter.ts'
import { applyFunction, type FunctionRequest } from './functionCells.ts'
import './formulaDialog.css'

export function FormulaDialog({ request, close, apply }: {
  request: FunctionRequest; close: () => void; apply: (command: Command) => void
}) {
  const body = useMemo(() => docToBody(request.state.doc), [request])
  const tables = useMemo(() => tablesIn(body), [body])
  const owner = tables.find(t => t.header.metadata.key === request.tableKey)!
  // Textarea selections use LF offsets even if a saved formula uses CRLF.
  const original = request.source?.replace(/\r\n?/g, '\n')
  const [source, setSource] = useState(original ?? '')
  const input = useRef<HTMLTextAreaElement>(null)
  const composing = useRef(false)
  const key: string = request.cell.attrs.key
  const preview = useFormulaResults(source.trim() ? body : undefined, key, source)
  const result = preview.results?.[key]
  const error = result?.kind === 'error' ? problemRange(source, result) : null
  const version = preview.languageVersion
  const invalid = (version !== 1 && version !== 2) || !result || !!error || original === source
  const replacing = request.source === undefined && request.cell.content.size > 0

  // Update the controlled value before moving the caret. A DOM-only setRangeText
  // can leave change tracking stale when the user immediately deletes a snippet.
  const caret = useRef<number | null>(null)
  useLayoutEffect(() => {
    if (caret.current === null) return
    input.current!.focus()
    input.current!.setSelectionRange(caret.current, caret.current)
    caret.current = null
  }, [source])

  function insert(snippet: string) {
    const field = input.current!
    const end = field.selectionStart + snippet.length
    const next = source.slice(0, field.selectionStart) + snippet + source.slice(field.selectionEnd)
    if (next === source) {
      field.focus()
      field.setSelectionRange(end, end)
    } else {
      caret.current = end
      setSource(next)
    }
  }

  return <WindowWidget title={request.source === undefined ? '関数セルに切り替え' : '式を編集'} mode="modal"
    className="formula-window" onClose={close}>
    <form className="formula-form" onSubmit={event => {
      event.preventDefault()
      if (!invalid && !composing.current) apply(applyFunction(source, version))
    }} onCompositionStart={() => { composing.current = true }} onCompositionEnd={() => { composing.current = false }}
    onKeyDown={event => {
      if (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) {
        if (event.key === 'Escape' || event.key === 'Enter') event.preventDefault()
      } else if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
        event.preventDefault()
      } else if (event.target === input.current && (event.ctrlKey || event.metaKey) && event.key === 'Enter') {
        event.preventDefault()
        event.currentTarget.requestSubmit()
      }
    }}>
      <section className="formula-entry" aria-label="式の入力">
        <div className="formula-target">{locationLabel(dataPoint(owner.header, request.slot))}</div>
        <label>式
          <textarea ref={input} value={source} autoFocus rows={4} spellCheck={false} autoCapitalize="off"
            aria-invalid={!!error} placeholder="例　cell_offset(0, -1).number() * 2"
            onChange={event => setSource(event.target.value)} />
        </label>
        <div className="formula-shortcuts">
          <span>このセル</span>
          <button type="button" onClick={() => insert('row_index()')}>行番号</button>
          <button type="button" onClick={() => insert('column_index()')}>列番号</button>
        </div>
        <p>見出しを除いて0から数えます。計算には「数値」を選び、先頭の = は省きます。</p>
        <div className="formula-previews">
          {replacing && <div>置き換える内容<div className="formula-output">
            {renderInline(readInline(request.cell), node => <ReferenceView node={node} preview />)}
          </div></div>}
          <div aria-live="polite">プレビュー
            <div className="formula-output">{source.trim() ? <FormulaContent cellKey={key} evaluation={preview} /> : '式を入力してください。'}</div>
            {error && <button type="button" className="formula-problem" onClick={() => {
              input.current!.focus()
              input.current!.setSelectionRange(error.start, error.end)
            }}>{error.character}文字目を確認</button>}
          </div>
        </div>
      </section>
      <FormulaPicker tables={tables} request={request} insert={insert} />
      <div className="formula-actions">
        <button type="button" onClick={close}>キャンセル</button>
        <button type="submit" disabled={invalid}>{replacing ? '内容を置き換えて確定' : '確定'}</button>
      </div>
    </form>
  </WindowWidget>
}
