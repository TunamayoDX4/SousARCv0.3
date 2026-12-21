import { useId, useMemo, useState } from 'react'
import type { EditorState, Transaction } from 'prosemirror-state'
import { DocumentContent } from '../reader/DocumentContent.tsx'
import type { BlockNode, EditableBody } from '../reader/types.ts'
import type { DocumentExport, ReferenceTarget } from '../references/types.ts'
import { defineExport, newExportId, selectionTarget, validExportName } from './referenceActions.ts'
import { rangeTarget, rowLabel, targetBlocks, targetIndex, targetLabels, type TargetIndex } from './referenceTargets.ts'
import { newKey } from './schema.ts'

type Kind = ReferenceTarget['kind']
export function ReferenceTargetPicker({ index, target, change }: {
  index: TargetIndex; target?: ReferenceTarget; change: (target?: ReferenceTarget) => void
}) {
  const [choice, setChoice] = useState<Kind>('blocks')
  const kind = target?.kind ?? choice
  const rows = [...index.rows.values()].filter(row => kind === 'blocks' ? !!row.parent
    : row.block.type === (kind === 'table' ? 'table' : 'section'))
  const valid = target && targetBlocks(index, target)
  const first = target?.kind === 'blocks' ? target.keys[0] : target?.key
  const start = first && index.rows.get(first)
  const ends = start ? rows.filter(row => row.parent === start.parent && row.index >= start.index && row.index < start.index + 128) : []
  return <>
    <label>対象の種類
      <select value={kind} onChange={event => {
        const next = event.target.value as Kind
        setChoice(next)
        if (start && next === 'blocks') change(rangeTarget(index, start.key))
        else if (start && next !== 'table' && next !== 'blocks' && start.block.type === 'section') change({ kind: next, key: start.key })
        else change()
      }}>
        {Object.entries(targetLabels).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
      </select>
    </label>
    <label>{kind === 'blocks' ? '開始ブロック' : kind === 'table' ? '表' : '見出し'}
      <select value={valid ? first : ''} onChange={event => {
        const key = event.target.value
        change(kind === 'blocks' ? rangeTarget(index, key) : { kind, key })
      }}>
        <option value="" disabled>{rows.length ? '原文から選択' : '該当する対象がありません'}</option>
        {rows.map(row => <option key={row.key} value={row.key}>{rowLabel(row)}</option>)}
      </select>
    </label>
    {target && !valid && <p role="alert">範囲が見つかりません。対象を選び直してください。</p>}
    {valid && target?.kind === 'blocks' && <label>終了ブロック
      <select aria-label="終了ブロック" value={target.keys.at(-1)} onChange={event => change(rangeTarget(index, target.keys[0], event.target.value))}>
        {ends.map(row => <option key={row.key} value={row.key}>{rowLabel(row)}</option>)}
      </select>
      <small>同じ親の連続したブロックを最大128個まで選べます。現在 {target.keys.length} 個</small>
    </label>}
  </>
}

export function TargetPreview({ blocks, body, title }: { blocks: BlockNode<true>[]; body: EditableBody; title: string }) {
  const tabId = useId()
  const [anchor] = useState(newKey)
  const preview = useMemo<EditableBody>(() => ({
    schema_version: body.schema_version,
    'doc-root': { type: 'section', anchor, heading: { level: 1, title }, children: blocks },
  }), [body, anchor, title, blocks])
  return <DocumentContent body={preview} tabId={tabId} archivePreview />
}

type ExportProps = {
  body: EditableBody; state: EditorState; close: () => void; apply: (tr: Transaction) => void
}

function ExportForm({ body, state, index, item, apply, close }: ExportProps & { index: TargetIndex; item?: DocumentExport }) {
  const initial = selectionTarget(state)
  const [id] = useState(() => item?.id ?? newExportId())
  const [name, setName] = useState(item?.name ?? '')
  const [target, setTarget] = useState(item?.target ?? initial)
  const [remove, setRemove] = useState(false)
  const preview = useMemo(() => target && targetBlocks(index, target), [index, target])
  const full = !item && (body.metadata?.exports?.length ?? 0) >= 256
  const invalid = !validExportName(name)
  return <>
    <div className="reference-fields">
      {!remove && <>
        <label>表示名<input aria-label="表示名" autoFocus type="text" value={name} onChange={event => setName(event.target.value)} />
          <small>空白以外を含む1行、128文字まで</small></label>
        {full && <p role="alert">輸出は1文書256件までです。</p>}
        {!initial && !item && <p>ブロック全体を選び直してください。</p>}
        {item && initial && <button type="button" onClick={() => setTarget(initial)}>本文の選択範囲に変更</button>}
        <ReferenceTargetPicker index={index} target={target} change={setTarget} />
        <small>{item ? '変更後も輸出 ID を維持します。' : '文書の保存後に輸入できます。閲覧権限は変わりません。'}</small>
      </>}
      {remove && <p role="alert">「{item?.name}」の輸出を解除しますか？ 原文は残り、この輸出を使う輸入は参照できなくなります。</p>}
    </div>
    {preview && <div className="reference-preview"><TargetPreview blocks={preview} body={body} title="プレビュー" /></div>}
    <div className="reference-dialog-actions">
      {item && !remove && <button type="button" onClick={() => setRemove(true)}>輸出を解除</button>}
      <button type="button" onClick={close}>キャンセル</button>
      <button type="button" disabled={!remove && (invalid || !preview || full)} onClick={() => {
        const tr = defineExport(state, id, remove ? null : { name, target: target! })
        if (tr) apply(tr)
      }}>{remove ? '解除する' : item ? '変更を確定' : '輸出を保存'}</button>
    </div>
  </>
}

export function ExportEditor(props: ExportProps & { list: boolean }) {
  const index = useMemo(() => targetIndex(props.body), [props.body])
  const items = props.body.metadata?.exports ?? []
  const [id, select] = useState(items.find(item => !targetBlocks(index, item.target))?.id ?? items[0]?.id)
  const item = props.list ? items.find(item => item.id === id) : undefined
  return <>
    {props.list && (items.length ? <label className="reference-wide">輸出定義
      <select value={id} onChange={event => select(event.target.value)}>
        {items.map(item => <option key={item.id} value={item.id}>
          {!targetBlocks(index, item.target) && '【要修復】'}{item.name} · {targetLabels[item.target.kind]} · {item.id}
        </option>)}
      </select>
    </label> : <p>輸出はありません。「輸出」から追加できます。</p>)}
    {(!props.list || item) ? <ExportForm key={item?.id} {...props} index={index} item={item} /> :
      <div className="reference-dialog-actions"><button type="button" onClick={props.close}>閉じる</button></div>}
  </>
}
