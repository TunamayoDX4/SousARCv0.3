import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { Transaction } from 'prosemirror-state'
import type { EditableBody } from '../reader/types.ts'
import { ReferenceProvider, ReferenceView } from '../references/ReferenceView.tsx'
import { readReferenceSource } from '../references/sources.ts'
import type { AnyReferenceNode, Reference, ReferenceTarget, SnippetReference } from '../references/types.ts'
import { rangeBasis } from '../wasm.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { referenceInfo } from './adapter.ts'
import { LinkSearch } from './LinkSearch.tsx'
import type { LinkPickerContext } from './linkPicker.ts'
import { prepareReference, referenceDestination, removeReference, selectedReference, selectionTarget, type ReferenceRequest } from './referenceActions.ts'
import { referenceLabels, rowLabel, selectedOutput, targetBlocks, targetIndex, targetLabels, type TargetIndex } from './referenceTargets.ts'
import { ExportEditor, ReferenceTargetPicker, TargetPreview } from './ReferenceTargetPicker.tsx'
import { inlineTarget, usableRangeBasis } from './referencePickerModel.ts'
import { newKey } from './schema.ts'
import './referenceDialog.css'

type Props = {
  request: ReferenceRequest
  body: EditableBody
  documentKey?: string
  context?: LinkPickerContext
  close: () => void
  apply: (tr: Transaction) => void
}
type Status = 'pending' | 'ready' | 'error'

function useSource(key: string | undefined) {
  const [attempt, retry] = useState(0)
  const request = useMemo(() => key && { key, attempt }, [key, attempt])
  const [result, setResult] = useState<{ request: typeof request; body?: EditableBody | null; limited?: boolean }>()
  const settled = request && request === result?.request ? result : undefined
  const active = useRef<{ request: typeof request; controller: AbortController }>(undefined)
  useEffect(() => {
    setResult(undefined)
    if (!request) return
    const controller = new AbortController()
    active.current = { request, controller }
    const { signal } = controller
    void readReferenceSource(request.key, signal, () => {
      controller.abort()
      setResult({ request })
    }).then(
      body => { if (!signal.aborted) setResult({ request, body }) },
      error => { if (!signal.aborted) setResult({ request, limited: error instanceof RangeError }) },
    )
    return () => controller.abort()
  }, [request])
  const problem = settled && settled.body === undefined
    ? settled.limited ? '参照の展開上限を超えました' : '参照先を利用できません'
    : undefined
  async function verify() {
    const current = active.current
    if (!request || !settled?.body || current?.request !== request || current.controller.signal.aborted) return false
    const { controller } = current
    try {
      const fresh = await readReferenceSource(request.key, controller.signal)
      if (controller.signal.aborted) return false
      if (JSON.stringify(fresh) === JSON.stringify(settled.body)) return true
    } catch {
      if (controller.signal.aborted) return false
    }
    controller.abort()
    setResult({ request })
    return false
  }
  return { body: settled?.body, problem, retry: () => retry(n => n + 1), verify }
}

function SnippetOptions({ value, update, index, setComposing, rowMode, setRowMode }: {
  rowMode: boolean; setRowMode: (value: boolean) => void
  setComposing: (composing: boolean) => void
  value: SnippetReference; update: (next: SnippetReference) => void; index: TargetIndex
}) {
  const { target, mode = 'full', query = '', depth = 6, lines = 24, chars = 360, keep_breaks = true, small_heading } = value
  const options = [...index.rows.values()].filter(row => row.block.type === 'table' || row.block.type === 'section')
  const fixed = rowMode || !!target
  const missing = target && !targetBlocks(index, target)
  const sourceKey = rowMode ? 'rows' : target && 'key' in target ? target.key : ''
  return <>
    <label>抜粋元<select value={sourceKey} onChange={event => {
      const block = index.rows.get(event.target.value)?.block
      const { query, depth, target, ...rest } = value
      setRowMode(event.target.value === 'rows')
      if (event.target.value === 'rows') update({ ...rest, mode: 'full' })
      else if (block?.type === 'table') update({ ...rest, mode: 'full', target: { kind: 'table', key: block.header.metadata.key } })
      else if (block?.type === 'section') update({ ...rest, mode: mode === 'full' ? 'headings' : mode,
        target: { kind: 'heading', key: block.anchor } })
      else update(rest)
    }}>
      <option value="">文書全体</option>
      <option value="rows">表の行</option>
      {missing && !rowMode && <option disabled value={sourceKey}>対象が見つかりません</option>}
      {options.map(row => <option key={row.key} value={row.key}>{rowLabel(row)}</option>)}
    </select></label>
    {rowMode && <ReferenceTargetPicker index={index} target={target?.kind === 'row' ? target : undefined}
      kinds={['row']} documentKey={value.document} change={next => {
        const { target, query, depth, ...rest } = value
        update({ ...rest, mode: 'full', ...(next?.kind === 'row' ? { target: next } : {}) })
      }} />}
    <label>抜粋方法<select value={mode} onChange={event => {
      const next = event.target.value as SnippetReference['mode']
      const { query, ...rest } = value
      update({ ...(next === 'full' ? rest : value), mode: next })
    }}>
      {target?.kind !== 'heading' && <option value="full">全体</option>}
      {!rowMode && target?.kind !== 'table' && <>
        <option value="headings">見出しのみ</option>
        <option value="sections">節（直下の本文を含む）</option>
      </>}
    </select></label>
    {!fixed && mode !== 'full' && <label>見出しの検索語
      <input aria-label="見出しの検索語" value={query} placeholder="例　北部 港"
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={event => {
          update({ ...value, query: event.currentTarget.value })
          setComposing(false)
        }}
        onChange={event => update({ ...value, query: event.target.value })} />
      <small>祖先を含めて全語が一致する見出しを抜粋します。256文字まで</small>
    </label>}
    <div className="reference-numbers">
      {!fixed && <label>深さ<input type="number" min={1} max={6} value={depth || ''}
        onChange={event => update({ ...value, depth: Number(event.target.value) })} /></label>}
      <label>行数<input type="number" min={1} max={60} value={lines || ''}
        onChange={event => update({ ...value, lines: Number(event.target.value) })} /></label>
      <label>各節の文字数<input type="number" min={1} max={480} value={chars || ''}
        onChange={event => update({ ...value, chars: Number(event.target.value) })} /></label>
    </div>
    <label><input type="checkbox" checked={keep_breaks}
      onChange={event => update({ ...value, keep_breaks: event.target.checked })} />改行を保持</label>
    <label><input type="checkbox" checked={!!small_heading}
      onChange={event => update({ ...value, small_heading: event.target.checked })} />見出しを小さくする</label>
  </>
}

function snippetValid({ target, lines = 24, chars = 360, depth = 6, query = '' }: SnippetReference, index: TargetIndex) {
  const within = (n: number, max: number) => Number.isInteger(n) && n >= 1 && n <= max
  return (!target || !!targetBlocks(index, target)) && within(lines, 60) && within(chars, 480)
    && within(depth, 6) && [...query].length <= 256
}

/** Both standalone references and formula inputs select from the same
 * authorized snapshot. A changed range always requires an explicit choice. */
export function useReferenceSelection(kind: Reference['kind'], original: Reference | undefined,
  { documentKey, context }: Pick<Props, 'documentKey' | 'context'>) {
  const [document, choose] = useState(original?.document)
  const [local, setLocal] = useState(kind === 'index' && !original?.document)
  const [open, setOpen] = useState(original?.kind === 'index' ? original.open ?? 2 : 2)
  const [exportId, setExportId] = useState(original?.kind === 'import' ? original.export_id : '')
  const [target, setTarget] = useState<ReferenceTarget | undefined>(original?.kind === 'retrieve' ? original.target : undefined)
  const [snippet, setSnippet] = useState<SnippetReference>(original?.kind === 'snippet' ? original : { kind: 'snippet', document: '' })
  const [rowMode, setRowMode] = useState(original?.kind === 'snippet' && original.target?.kind === 'row')
  const [composing, setComposing] = useState(false)
  const source = useSource(local ? undefined : document)
  const index = useMemo(() => source.body && targetIndex(source.body), [source.body])
  const definitions = source.body?.metadata?.exports ?? []
  const definition = definitions.find(item => item.id === exportId)
  const searching = !local && !document
  const missing = exportId && !definition
  const resolvedTarget = kind === 'import' ? definition?.target : kind === 'retrieve' ? target : undefined
  const blocks = index && resolvedTarget && targetBlocks(index, resolvedTarget)
  const targetValid = !!blocks
  const inline = resolvedTarget?.kind === 'result'
    ? !!index && targetValid && selectedOutput(index, resolvedTarget)?.kind !== 'blocks'
    : resolvedTarget ? inlineTarget(resolvedTarget) : undefined

  // An old basis remains bound to its original selection. Only an explicit
  // choice from the currently authorized source may mint a new basis.
  const [chosenSource, setChosenSource] = useState<EditableBody>()
  const range = kind === 'retrieve' && target?.kind === 'range' && targetValid ? target : undefined
  const basisRequest = useMemo(() => range && document && source.body ? { range, document, body: source.body } : undefined,
    [range, document, source.body])
  const [basisResult, setBasisResult] = useState<{ request: typeof basisRequest; value?: string }>()
  useEffect(() => {
    if (!basisRequest) return
    let active = true
    const request = basisRequest
    async function check() {
      try {
        const value = await rangeBasis(request.document, request.body, request.range)
        if (active) setBasisResult({ request, value })
      } catch {
        if (active) setBasisResult({ request })
      }
    }
    void check()
    return () => { active = false }
  }, [basisRequest])
  const checkedBasis = basisRequest && basisResult?.request === basisRequest ? basisResult : undefined
  const explicitChoice = !!source.body && chosenSource === source.body
  const originalBasis = original?.kind === 'retrieve' && original.document === document && target === original.target
    ? original.basis : undefined
  const basis = usableRangeBasis(checkedBasis?.value, originalBasis, explicitChoice)

  let ref: Reference | undefined
  if (local) ref = { kind: 'index', open }
  else if (document && index) {
    if (kind === 'index') ref = { kind, document, open }
    if (kind === 'import' && definition && targetValid) ref = { kind, document, export_id: exportId }
    if (kind === 'retrieve' && target && targetValid && (target.kind !== 'range' || basis)) {
      ref = target.kind === 'range' ? { kind, document, target, basis } : { kind, document, target }
    }
    if (kind === 'snippet' && !composing && (!rowMode || snippet.target?.kind === 'row') && snippetValid(snippet, index)) {
      ref = { ...snippet, document }
    }
  }
  const fields = (
    <>
      {kind === 'index' && <label>目次の文書<select value={local ? 'local' : 'other'}
        onChange={event => setLocal(event.target.value === 'local')}>
        <option value="local">この文書</option><option value="other">別の文書</option>
      </select></label>}
      {searching && <LinkSearch context={context} hidden={false} excludeKey={documentKey} onSelect={entry => {
        setExportId('')
        setTarget(undefined)
        setChosenSource(undefined)
        setRowMode(false)
        setSnippet({ kind: 'snippet', document: entry.key })
        choose(entry.key)
      }} />}
      {!local && document && <>
        <button type="button" onClick={() => choose(undefined)}>文書を選び直す</button>
        {source.problem ? <p role="alert">{source.problem} <button type="button" onClick={source.retry}>再試行</button></p>
          : source.body === null ? <p>本文がありません。</p>
          : !source.body ? <p role="status">原文を取得中…</p>
          : <small>保存済みの原文　{source.body['doc-root'].heading.title} · {document}</small>}
      </>}
      {index && kind === 'import' && (definitions.length ? <label>輸出定義
        <select value={exportId} onChange={event => setExportId(event.target.value)}>
          <option value="" disabled>輸出を選択</option>
          {missing && <option value={exportId} disabled>輸出が見つかりません</option>}
          {definitions.map(item => <option key={item.id} value={item.id}>
            {!targetBlocks(index, item.target) && '【要修復】'}{item.name} · {targetLabels[item.target.kind]} · {item.id}
          </option>)}
        </select>
      </label> : <p>輸出がありません。原文から直接選ぶには「取寄」を使います。</p>)}
      {kind === 'import' && definition && !targetValid && <p role="alert">輸出の範囲が見つかりません。別の輸出を選ぶか、元文書で修復してください。</p>}
      {index && kind === 'retrieve' && <ReferenceTargetPicker target={target} change={next => {
        setTarget(next)
        setChosenSource(source.body ?? undefined)
      }} index={index} documentKey={document} />}
      {range && (checkedBasis ? !basis && <p role="alert">文中の範囲を確認できません。原文を読んで範囲を選び直してください。</p>
        : <p role="status">範囲を照合中…</p>)}
      {index && kind === 'snippet' && <SnippetOptions value={snippet} update={setSnippet} index={index} setComposing={setComposing} rowMode={rowMode} setRowMode={setRowMode} />}
      {kind === 'index' && !searching && <label>初期展開レベル
        <select value={open} onChange={event => setOpen(Number(event.target.value))}>
          {[0, 1, 2, 3, 4, 5, 6].map(level => <option key={level} value={level}>{level || '0（すべて閉じる）'}</option>)}
        </select>
      </label>}
    </>
  )
  return { fields, ref, inline, source, document, local, index, searching, blocks }
}

function InsertForm({ request: { state, action }, body, documentKey, context, apply, close, kind }: Props & { kind: Reference['kind'] }) {
  const previous = selectedReference(state)
  const original = action === 'edit' ? previous?.ref : undefined
  const selection = useReferenceSelection(kind, original, { documentKey, context })
  const { fields, ref, source, document, local, index, searching } = selection
  const inline = selection.inline ?? (!!original && previous?.type === 'inline_reference')
  const [key] = useState(newKey)
  const [replaceRequested, setReplace] = useState(false)
  const canReplace = !!referenceDestination(state, true, inline)
  const replace = !!original || (replaceRequested && canReplace)
  const destination = referenceDestination(state, replace, inline)
  const formMismatch = !!original && inline !== (previous?.type === 'inline_reference')
  const replaced = useMemo(() => {
    const selection = replace && !original && selectionTarget(state, inline ? 'range' : 'blocks')
    return selection && targetBlocks(targetIndex(body), selection)
  }, [state, replace, body, original, inline])
  const signature = JSON.stringify(ref)
  // Preview the actual prospective document, including the reference at its
  // intended position. The provider retains the authorized source cache.
  const prepared = useMemo(() => ref && !formMismatch ?
    prepareReference(state, ref, replace, inline) : undefined, [state, signature, formMismatch, replace, inline])
  const transaction = prepared?.transaction
  const limit = !transaction && !formMismatch && !!destination && referenceInfo(state.doc).count >= 512 &&
    (!replace || !!ref)
  const prospective = prepared?.body ?? body
  const previewKey = transaction && destination ? transaction.doc.nodeAt(destination.from)?.attrs.key ?? key : key
  const spec: AnyReferenceNode | undefined = ref && (inline && (ref.kind === 'import' || ref.kind === 'retrieve') ?
    { type: 'inline_reference', key: previewKey, ref } : { type: 'block_reference', key: previewKey, ref })
  const previewToken = useMemo(() => ({ signature, prospective, source: source.body, replace, inline }),
    [signature, prospective, source.body, replace, inline])
  const [previewStatus, setPreviewStatus] = useState<{ token: typeof previewToken; status: Status }>()
  const onStatus = useCallback((status: Status) => setPreviewStatus({ token: previewToken, status }), [previewToken])
  const ready = !!transaction && previewStatus?.token === previewToken && previewStatus.status === 'ready'
  const [saving, setSaving] = useState(false)
  const live = useRef<typeof previewToken | undefined>(previewToken)
  useLayoutEffect(() => {
    live.current = ready ? previewToken : undefined
    return () => { live.current = undefined }
  }, [previewToken, ready])
  async function confirm() {
    if (!ready || !transaction || saving) return
    setSaving(true)
    const verified = local || await source.verify()
    if (live.current !== previewToken) { setSaving(false); return }
    setSaving(false)
    if (verified) apply(transaction)
  }
  return <>
    <div className="reference-fields">
      {fields}
    </div>
    <div className="reference-fields">
      <strong>挿入位置</strong>
      <p>{inline ? '文中の参照' : 'ブロック参照'}</p>
      {!original && canReplace && <label><input type="checkbox" checked={replace}
        onChange={event => setReplace(event.target.checked)} />{inline ? '選択文字範囲を置き換える' : '選択ブロックを置き換える'}</label>}
      {formMismatch ? <p role="alert">現在の参照と同じ挿入形式の対象を選んでください。</p>
        : destination ? <p>{destination.label}{!replace && destination.context && '　…' + destination.context}</p>
          : <p role="alert">{inline ? '段落または通常セルの挿入位置・置換範囲を選んでください。' : '挿入できる段落かブロックを選択してください。'}</p>}
      {limit && <p role="alert">参照は1文書512個までです。</p>}
      {replace && destination && !formMismatch && <>
        <strong>置き換える内容</strong>
        <div className="reference-preview">{original && previous ?
          previous.ref.document === document && !local && !index ? '参照先を利用できません' :
            <ReferenceProvider body={body} documentKey={documentKey}><ReferenceView node={previous} preview /></ReferenceProvider>
          : replaced ? <TargetPreview blocks={replaced} body={body} documentKey={documentKey} title="選択範囲" /> : destination.previous}</div>
      </>}
      <strong>プレビュー</strong>
      <div className="reference-preview" aria-live="polite">
        <ReferenceProvider key={local ? 'local' : document} body={prospective} documentKey={documentKey} disabled={!local && !index} draft>
          {spec ? <ReferenceView node={spec} preview onStatus={onStatus} />
            : searching ? '文書を選択してください。' : '対象と条件を確認してください。'}
        </ReferenceProvider>
      </div>
      {spec && <details><summary>保存する参照指定</summary>
        <pre className="reference-saved-spec">{JSON.stringify(spec, null, 2)}</pre>
      </details>}
    </div>
    <div className="reference-dialog-actions">
      <button type="button" onClick={close}>キャンセル</button>
      <button type="button" disabled={!ready || saving} onClick={() => void confirm()}>{original ? '変更を確定' : replace ? '置き換えて挿入' : '挿入'}</button>
    </div>
  </>
}

export function ReferenceDialog(props: Props) {
  const { request: { action, state }, body, documentKey, close, apply } = props
  const current = selectedReference(state)
  const composing = useRef(false)
  const title = action === 'export' ? '輸出' : action === 'exports' ? '輸出一覧' :
    action === 'edit' || action === 'remove' ? referenceLabels[current!.ref.kind] + (action === 'edit' ? 'を変更' : 'を解除')
    : referenceLabels[action]
  useEffect(() => {
    window.addEventListener('sousarc-session-expired', close)
    return () => window.removeEventListener('sousarc-session-expired', close)
  }, [close])
  const guarded = (tr: Transaction) => { if (!composing.current) apply(tr) }
  return <WindowWidget mode="modal" title={title} className="reference-dialog" onClose={close}>
    <div className="reference-dialog-grid" onCompositionStart={() => { composing.current = true }}
      onCompositionEnd={() => { composing.current = false }} onKeyDownCapture={event => {
        if (event.key !== 'Enter' && event.key !== 'Escape') return
        if (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) {
          event.preventDefault()
          event.stopPropagation()
        } else if (event.key === 'Escape') {
          event.preventDefault()
          event.stopPropagation()
          if (!event.repeat) close()
        }
      }}>
      {action === 'export' || action === 'exports' ?
        <ExportEditor list={action === 'exports'} body={body} documentKey={documentKey} state={state} close={close} apply={guarded} /> :
        action === 'remove' ? <>
          <p>選択した参照を解除しますか？ 取得した内容は本文に残りません。</p>
          <div className="reference-preview"><ReferenceProvider body={body} documentKey={documentKey}>
            <ReferenceView node={current!} preview />
          </ReferenceProvider></div>
          <div className="reference-dialog-actions">
            <button type="button" onClick={close}>キャンセル</button>
            <button type="button" onClick={() => guarded(removeReference(state)!)}>解除する</button>
          </div>
        </> : <InsertForm {...props} kind={action === 'edit' ? current!.ref.kind : action} apply={guarded} />}
    </div>
  </WindowWidget>
}
