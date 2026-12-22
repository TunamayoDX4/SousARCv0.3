import { useMemo, useState } from 'react'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { FormulaContent } from '../reader/DocumentContent.tsx'
import type { EditableBody, FunctionOutput } from '../reader/types.ts'
import { calculatedOutput, canInsertFunction, placeholderOutput, prepareBodyFunction, type BodyRequest } from './bodyFunctions.ts'
import { dispatchBlockChange } from './blockDeletion.ts'
import { FormulaForm, type FormulaActions } from './FormulaForm.tsx'
import { outputUsages } from './functionClipboard.ts'
import { regionIssue, type BodyFunction } from './functionRegion.ts'
import { invalidExports } from './referenceTargets.ts'
import { newKey, schema } from './schema.ts'

function named<T extends { name?: string }>(item: T, name: string): T {
  const next = { ...item }
  if (name) next.name = name
  else delete next.name
  return next
}

function placementLabel({ state: { selection, doc }, original }: BodyRequest, block: boolean) {
  const { $from, $to, from, to } = selection
  if ($from.parent.type === schema.nodes.paragraph) {
    const left = doc.textBetween($from.start(), from).slice(-32)
    const right = doc.textBetween(to, $to.end()).slice(0, 32)
    return [left, block ? '［ブロック関数］' : '［インライン関数］', right].filter(Boolean).join(block ? '\n' : '')
  }
  if (block) return original ? '選択中のブロック関数' : 'ブロックの境界に挿入'
  if ($from.nodeBefore?.type === schema.nodes.paragraph) return '直前の段落の末尾に移動'
  if ($to.nodeAfter?.type === schema.nodes.paragraph) return '直後の段落の先頭に移動'
  return '同じ位置に段落を作って挿入'
}

export function BodyFormulaDialog({ request, body, close, apply }: FormulaActions & {
  request: BodyRequest; body: EditableBody
}) {
  const { original, state } = request
  const [region, setRegion] = useState<BodyFunction>(() => original ?? {
    type: request.type, key: newKey(), outputs: [placeholderOutput()],
  })
  const [key, setKey] = useState(request.outputKey ?? region.outputs[0].key)
  const { outputs } = region
  const index = outputs.findIndex(output => output.key === key)
  const output = outputs[index]
  const usages = useMemo(() => original ? outputUsages(state.doc, new Map([[key, original.key]])) : [],
    [original, state.doc, key])
  const [source, setSource] = useState(original ? output.formula.source : '')
  const block = region.type === 'block_function'
  const multiple = outputs.length > 1
  const replacing = !original && !state.selection.empty
  // A previous list result cannot be the inline trial definition while changing placement.
  const trialRegion = useMemo(() => !block && output.kind === 'blocks' ? {
    ...region, outputs: outputs.with(index, { ...output, kind: 'number', formula: { language_version: 1, source: '0' } }),
  } : region, [region, block, index, output, outputs])
  const trial = useMemo(() => prepareBodyFunction(request, trialRegion), [request, trialRegion])
  const issue = regionIssue(trialRegion)
  const preview = useFormulaResults(source.trim() ? trial?.body : undefined, key, source)

  // Stage a completed expression before switching outputs. The temporary 0 used
  // for a new target never becomes its formula unless the author actually types it.
  const staged = useMemo(() => {
    const value = calculatedOutput(output, source, preview)
    return value && { ...region, outputs: outputs.with(index, value) }
  }, [region, outputs, index, output, source, preview])
  const ready = useMemo(() => staged && prepareBodyFunction(request, staged), [request, staged])
  const checked = useFormulaResults(multiple ? ready?.body : undefined)
  const failed = multiple && ready && checked.results &&
    outputs.find(item => !checked.results![item.key] || checked.results![item.key].kind === 'error')
  const invalid = !ready || ready.tr.doc.eq(state.doc) || !!issue || (multiple && (!checked.results || checked.failed || failed))
  const detached = useMemo(() => {
    if (!trial || !body.metadata?.exports?.length) return []
    const existing = new Set(invalidExports(body).map(item => item.id))
    return invalidExports(trial.body).filter(item => !existing.has(item.id))
  }, [trial, body])
  function select(next: BodyFunction, item: FunctionOutput, text = item.formula.source) {
    setRegion(next)
    setKey(item.key)
    setSource(text)
  }
  function add() {
    if (!staged) return
    const next = placeholderOutput()
    select({ ...staged, outputs: [...staged.outputs, next] }, next, '')
  }
  function remove() {
    const next = outputs.filter(item => item.key !== key)
    select({ ...region, outputs: next }, next[Math.min(index, next.length - 1)])
  }
  function move(delta: number) {
    const other = index + delta
    setRegion({ ...region, outputs: outputs.with(index, outputs[other]).with(other, output) })
  }
  const submit = invalid ? undefined : () => apply((current, dispatch, view) => {
    if (current.doc !== state.doc || !current.selection.eq(state.selection)) return false
    if (view) dispatchBlockChange(view, ready.tr)
    else dispatch?.(ready.tr)
    return true
  })

  return <FormulaForm title={original ? '本文関数を編集' : '本文関数を挿入'} body={trial?.body ?? body}
    current={key} block={block} preview={preview} source={source} setSource={setSource}
    replacing={replacing && (state.doc.textBetween(state.selection.from, state.selection.to) || '選択範囲')}
    submit={submit} close={close} issue={issue} warning={<>
      {usages.length > 0 && <details>
        <summary>この出力の利用箇所（{usages.length}件）</summary>
        <ul>{usages.map((usage, i) => <li key={i}>{usage}</li>)}</ul>
      </details>}
      {multiple && ready && <div aria-live="polite">
        {checked.failed ? '出力を再計算できません。' : !checked.results ? 'すべての出力を確認中…' :
          failed ? `「${failed.name}」の式を確認してください。` : 'すべての出力を確認しました。'}
      </div>}
      {multiple && checked.results && outputs.map(item => item.key !== key && <div key={item.key}>
        {item.name}<div className="formula-output"><FormulaContent cellKey={item.key} block evaluation={checked} /></div>
      </div>)}
      {detached.length > 0 && <p role="alert">次の輸出は範囲の再選択が必要になります。{detached.map(item => item.name).join('、')}</p>}
    </>}>
    <div className="formula-fields">
      <label>配置
        <select value={region.type} onChange={event => setRegion({ ...region, type: event.target.value as BodyFunction['type'] })}>
          <option value="inline_function" disabled={multiple || (!original && !canInsertFunction(state, 'inline_function'))}>
            インライン関数
          </option>
          <option value="block_function">ブロック関数</option>
        </select>
      </label>
      <label>領域名<input value={region.name ?? ''} placeholder="任意"
        onChange={event => setRegion(named(region, event.target.value))} /></label>
    </div>
    <p className="formula-sample">{placementLabel(request, block)}</p>
    {multiple && <div className="formula-fields">
      <label>編集する出力
        <select value={key} disabled={!staged && source !== output.formula.source} onChange={event => {
          const next = staged ?? region
          select(next, next.outputs.find(item => item.key === event.target.value)!)
        }}>
          {outputs.map((item, i) => <option key={item.key} value={item.key}>{i + 1}　{item.name || '未入力'}</option>)}
        </select>
      </label>
      <button type="button" disabled={!index} onClick={() => move(-1)}>上へ</button>
      <button type="button" disabled={index === outputs.length - 1} onClick={() => move(1)}>下へ</button>
      <button type="button" onClick={remove}>出力を削除</button>
    </div>}
    <div className="formula-fields">
      <label>出力名<input value={output.name ?? ''} placeholder={multiple ? '必須' : '任意'}
        onChange={event => setRegion({ ...region, outputs: outputs.with(index, named(output, event.target.value)) })} /></label>
      {block && <button type="button" onClick={add} disabled={!staged || !output.name || outputs.length >= 32}>出力を追加</button>}
    </div>
    {block && !multiple && !output.name &&
      <p>出力を追加するには、先にこの出力に名前を付けてください。</p>}
  </FormulaForm>
}
