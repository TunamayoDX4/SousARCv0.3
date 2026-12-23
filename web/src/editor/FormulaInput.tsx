import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { CellFormula } from '../reader/types.ts'
import { useReferences } from '../references/ReferenceView.tsx'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import type { LinkPickerContext } from './linkPicker.ts'
import { useReferenceSelection } from './ReferenceDialog.tsx'
import { TargetPreview } from './ReferenceTargetPicker.tsx'
import { referenceLabels, targetLabels } from './referenceTargets.ts'

type Input = NonNullable<CellFormula['input']>
export type InputProps = {
  context?: LinkPickerContext
  external?: Input
  setExternal: (value?: Input, initialSource?: string) => void
}

const methods = { inner: '装飾付きの内容', text: '文字列', number: '数値', blocks: 'ブロック' }
const expression = (method: string) => `selected().${method}()`

function InputPicker({ external, context, cell, block, blank, close, setExternal }: InputProps & {
  cell: boolean; block: boolean; blank: boolean; close: () => void
}) {
  const references = useReferences()
  const [kind, setKind] = useState<Input['kind']>(external?.kind ?? 'import')
  const { fields, ref, inline, index, blocks, source } = useReferenceSelection(kind, external,
    { context, documentKey: references?.documentKey })
  const [method, setMethod] = useState('inner')
  const selected = ref?.kind === 'import' || ref?.kind === 'retrieve' ? ref : undefined
  const initial = blank ? expression(inline ? method : 'blocks') : undefined
  const [checking, setChecking] = useState(false)
  const composing = useRef(false)
  const signature = JSON.stringify(selected)
  const token = useMemo(() => ({ signature, initial, index }), [signature, initial, index])
  const current = useRef<typeof token>(undefined)
  useLayoutEffect(() => {
    current.current = token
    return () => { current.current = undefined }
  }, [token])
  async function confirm() {
    if (!selected || checking || composing.current || (cell && !inline)) return
    setChecking(true)
    const verified = await source.verify()
    setChecking(false)
    if (!verified || current.current !== token) return
    setExternal(selected, initial)
    close()
  }
  return <WindowWidget mode="modal" title="関数の外部入力" className="reference-dialog" onClose={close}>
    <div className="reference-dialog-grid"
      onCompositionStart={event => { event.stopPropagation(); composing.current = true }}
      onCompositionEnd={event => { event.stopPropagation(); composing.current = false }}
      onKeyDownCapture={event => {
        if ((event.key === 'Enter' || event.key === 'Escape') &&
            (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)) {
          event.preventDefault()
          event.stopPropagation()
        }
      }}>
      <div className="reference-fields">
        <label>入力方法
          <select value={kind} onChange={event => setKind(event.target.value as Input['kind'])}>
            <option value="import">輸入（輸出された範囲や計算結果）</option>
            <option value="retrieve">取寄（原文から範囲を指定）</option>
          </select>
        </label>
        {fields}
      </div>
      <div className="reference-fields">
        {blocks && index && selected ? <>
          <div className="reference-preview"><TargetPreview body={index.body} blocks={blocks}
            documentKey={selected.document} title="選択した内容" /></div>
          {!inline && !block && <p role="alert">この入力はブロック関数でのみ使えます。</p>}
          {blank && inline && <label>式に入れる値
            <select value={method} onChange={event => setMethod(event.target.value)}>
              <option value="inner">装飾を保つ</option><option value="text">文字列</option><option value="number">数値</option>
            </select>
          </label>}
          {initial ? <p>式に <code>{initial}</code> を入れて試算します。</p> :
            <p>式はそのままで入力を変更します。{inline ? '装飾・文字列・数値を取り出せます。' : 'selected().blocks() で表示できます。'}</p>}
        </> : <p>文書と対象を選ぶと、ここに内容を表示します。</p>}
      </div>
      <div className="reference-dialog-actions">
        <button type="button" onClick={close}>キャンセル</button>
        <button type="button" disabled={!selected || checking || (cell && !inline)} onClick={() => void confirm()}>この入力を使う</button>
      </div>
    </div>
  </WindowWidget>
}

export function FormulaInput({ insert, block, blank, ...props }: InputProps & {
  insert: (snippet: string) => void; cell: boolean; block: boolean; blank: boolean
}) {
  const { external, setExternal } = props
  const [open, setOpen] = useState(false)
  return <div className="formula-external" role="group" aria-label="外部入力">
    <div className="formula-shortcuts">
      <button type="button" onClick={() => setOpen(true)}>{external ? '外部入力を選び直す' : '外部入力を選ぶ'}</button>
      {external ? <button type="button" onClick={() => setExternal()}>入力を解除</button> : <span>別文書の範囲や計算結果を使う</span>}
    </div>
    {external && <>
      <details>
        <summary>{referenceLabels[external.kind]} ・ {external.kind === 'import' ? '輸出定義' : targetLabels[external.target.kind]}の指定</summary>
        <pre className="reference-saved-spec">{JSON.stringify(external, null, 2)}</pre>
      </details>
      <div className="formula-shortcuts">
        <span>外部入力</span>
        {Object.entries(methods).map(([key, label]) => (key !== 'blocks' || block) &&
          <button type="button" key={key} title={expression(key)} onClick={() => insert(expression(key))}>{label}を挿入</button>)}
      </div>
    </>}
    {open && <InputPicker {...props} block={block} blank={blank} close={() => setOpen(false)} />}
  </div>
}
