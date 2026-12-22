import { useLayoutEffect, useMemo, useRef, type ReactNode } from 'react'
import type { Command } from 'prosemirror-state'
import { functionRegions, problemRange, tablesIn, type Evaluation } from '../functions/values.ts'
import { FormulaContent } from '../reader/DocumentContent.tsx'
import type { EditableBody } from '../reader/types.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { FormulaInput, type InputProps } from './FormulaInput.tsx'
import { FormulaPicker } from './FormulaPicker.tsx'
import { outputLabels, referencedNames } from './functionRegion.ts'
import type { FunctionRequest } from './functionCells.ts'
import './formulaDialog.css'

export type FormulaActions = Pick<InputProps, 'context'> & { close: () => void; apply: (command: Command) => void }

export function FormulaForm({ title, request, body, current, preview, source, setSource, close, submit,
  replacing, block = false, children, warning, issue, ...external }: InputProps & {
  title: string; request?: FunctionRequest; body: EditableBody; current: string; preview: Evaluation
  source: string; setSource: (value: string) => void; close: () => void; submit?: () => void
  replacing?: ReactNode; block?: boolean; children: ReactNode; warning?: ReactNode; issue?: string
}) {
  const tables = useMemo(() => tablesIn(body), [body])
  const { regions, paths } = useMemo(() => {
    const paths = new Map<string, string>()
    return { regions: functionRegions(body, paths), paths }
  }, [body])
  const names = useMemo(() => referencedNames(source, regions), [source, regions])
  const result = preview.results?.[current]
  const error = result?.kind === 'error' ? problemRange(source, result) : null
  const input = useRef<HTMLTextAreaElement>(null)
  const composing = useRef(false)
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
    const next = field.value.slice(0, field.selectionStart) + snippet + field.value.slice(field.selectionEnd)
    if (next === field.value) {
      field.focus()
      field.setSelectionRange(end, end)
    } else {
      caret.current = end
      setSource(next)
    }
  }

  return <WindowWidget title={title} mode="modal"
    className={request ? 'formula-window' : 'formula-window body-formula-window'} onClose={close}>
    <form className="formula-form" onSubmit={event => {
      event.preventDefault()
      if (!composing.current) submit?.()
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
        {children}
        <label>式
          <textarea ref={input} value={source} autoFocus rows={4} spellCheck={false} autoCapitalize="off"
            aria-invalid={!!error} placeholder={request ? '例　cell_offset(0, -1).number() * 2' : '例　1 + 2'}
            onChange={event => setSource(event.target.value)} />
        </label>
        <FormulaInput key={current} {...external} cell={!!request} block={block} blank={!source.trim()} insert={insert} />
        {names.length > 0 && <p className="formula-sample">使用中の出力　{names.join('、')}</p>}
        {request && <div className="formula-shortcuts">
          <span>このセル</span>
          <button type="button" onClick={() => insert('row_index()')}>行番号</button>
          <button type="button" onClick={() => insert('column_index()')}>列番号</button>
        </div>}
        <p>見出しを除いて0から数えます。計算には「数値」を選び、先頭の = は省きます。</p>
        <div className="formula-previews">
          {replacing && <div>置き換える内容<div className="formula-output">
            {replacing}
          </div></div>}
          <div aria-live="polite">プレビュー
            {result && result.kind !== 'error' && `（${outputLabels[result.kind]}）`}
            <div className="formula-output">{issue || (source.trim() ?
              <FormulaContent cellKey={current} block={block} evaluation={preview} /> : '式を入力してください。')}</div>
            {error && <button type="button" className="formula-problem" onClick={() => {
              input.current!.focus()
              const offset = (at: number) => source.slice(0, at).replace(/\r\n?/g, '\n').length
              input.current!.setSelectionRange(offset(error.start), offset(error.end))
            }}>{error.character}文字目を確認</button>}
          </div>
        </div>
        {warning}
      </section>
      <FormulaPicker key={String(block)} body={body} paths={paths} tables={tables} regions={regions}
        block={block} current={current} request={request} insert={insert} />
      <div className="formula-actions">
        <button type="button" onClick={close}>キャンセル</button>
        <button type="submit" disabled={!submit}>{replacing ? '内容を置き換えて確定' : '確定'}</button>
      </div>
    </form>
  </WindowWidget>
}
