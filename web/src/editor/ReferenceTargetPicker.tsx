import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { NodeSelection, type EditorState, type Transaction } from 'prosemirror-state'
import { inlineLabel } from '../functions/values.ts'
import { DocumentContent } from '../reader/DocumentContent.tsx'
import type { TableSlot } from '../reader/tableGrid.ts'
import type { BlockNode, EditableBody, RealTableCell, TableNode } from '../reader/types.ts'
import { cellTarget, rectTarget, rowTarget, type GridArea, type GridProposal } from '../references/gridTarget.ts'
import { lineTarget, rangeFromOffsets, rangeOffsets } from '../references/rangeTarget.ts'
import type { DocumentExport, ExportTarget, RectTarget, ReferenceTarget, RowTarget } from '../references/types.ts'
import { isRegion, outputLabels, readRegion } from './functionRegion.ts'
import { defineExport, newExportId, selectionGridProposal, selectionTarget, validExportName } from './referenceActions.ts'
import { gridAreaLabel, gridCoordinates, pickerGrid, rangeParents, rangePickerText } from './referencePickerModel.ts'
import { rangeTarget, rowLabel, targetBlocks, targetIndex, targetLabels, type TargetIndex } from './referenceTargets.ts'

type Kind = ReferenceTarget['kind']
type GridKind = 'row' | 'rect' | 'cell'
type Change = (target?: ReferenceTarget) => void
type Proposal = GridProposal<RowTarget | RectTarget>

function Expansion({ proposal, accept }: { proposal: Proposal; accept: () => void }) {
  return <div className="reference-expansion" role="group" aria-label="結合セルの範囲拡大">
    <p role="alert">結合セルを含めるため、範囲を {gridAreaLabel(proposal.area)} に拡大します。</p>
    <button type="button" onClick={accept}>拡大した範囲を採用</button>
  </div>
}

function CurrentSelection({ state, change }: { state: EditorState; change: Change }) {
  const [pending, setPending] = useState<Proposal>()
  const choices = useMemo(() => ([
    ['本文の選択範囲に変更', selectionTarget(state)],
    ['この行', selectionTarget(state, 'line')],
    ['表全体', selectionTarget(state, 'table')],
    ['実セル', selectionTarget(state, 'cell')],
    ['連続ブロック', selectionTarget(state, 'blocks')],
  ] as const).filter(([, target]) => target), [state])
  const grids = useMemo(() => (['row', 'rect'] as const).map(kind => [kind, selectionGridProposal(state, kind)] as const), [state])
  if (!choices.length && !grids.some(([, proposal]) => proposal)) return null
  return <div className="reference-current-selection" role="group" aria-label="編集中の本文から選択">
    <small>編集中の本文から選択</small>
    <div className="reference-choice-buttons">
      {choices.map(([label, value]) => <button type="button" key={label} onClick={() => { setPending(undefined); change(value) }}>{label}</button>)}
      {grids.map(([kind, proposal]) => proposal && <button type="button" key={kind} onClick={() => {
        setPending(proposal.expanded ? proposal : undefined)
        change(proposal.expanded ? undefined : proposal.target)
      }}>{targetLabels[kind]}</button>)}
    </div>
    {pending && <Expansion proposal={pending} accept={() => { change(pending.target); setPending(undefined) }} />}
  </div>
}

function TextRange({ index, parent, children, target, change }: {
  index: TargetIndex; parent: string; children: Parameters<typeof rangePickerText>[0]; target?: ReferenceTarget; change: Change
}) {
  const display = useMemo(() => rangePickerText(children), [children])
  const area = target?.kind === 'range' && target.parent === parent ? rangeOffsets(index.body, target) : undefined
  const initial = area && { from: display.toDisplay(area.from)!, to: display.toDisplay(area.to)! }
  const field = useRef<HTMLTextAreaElement>(null)
  const [selection, setSelection] = useState(initial ?? { from: 0, to: 0 })
  useLayoutEffect(() => {
    if (initial) field.current?.setSelectionRange(initial.from, initial.to)
  }, [initial?.from, initial?.to])
  const from = display.toSource(selection.from), to = display.toSource(selection.to)
  const selected = from !== undefined && to !== undefined ? rangeFromOffsets(index.body, parent, from, to) : undefined
  const line = from === undefined ? undefined : lineTarget(index.body, parent, from)
  const [error, setError] = useState(false)
  function accept(next: ReferenceTarget | undefined) {
    if (!next) { setError(true); change(); return }
    change(next)
    if (next.kind === 'range') {
      const offsets = rangeOffsets(index.body, next)
      if (offsets) {
        const start = display.toDisplay(offsets.from)!, end = display.toDisplay(offsets.to)!
        setSelection({ from: start, to: end })
        field.current?.setSelectionRange(start, end)
      }
    }
    setError(false)
  }
  return <>
    <label>原文（文字を選択）
      <textarea ref={field} readOnly rows={7} value={display.display} onKeyDown={event => {
        // Some browsers select the whole dialog from a read-only text area.
        if (!event.nativeEvent.isComposing && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey &&
          event.key.toLowerCase() === 'a') {
          event.preventDefault()
          event.currentTarget.select()
        }
      }} onSelect={event => {
        const { selectionStart: from, selectionEnd: to } = event.currentTarget
        setSelection({ from, to })
        if (initial && from !== to && (from !== initial.from || to !== initial.to)) change()
        setError(false)
      }} />
    </label>
    <small>文字をドラッグするか、矢印と Shift キーで選択します。ルビ・画像・参照は表示されたまとまり全体を選びます。</small>
    <div className="reference-choice-buttons">
      <button type="button" disabled={selection.from === selection.to} onClick={() => accept(selected)}>選択した文字範囲を採用</button>
      <button type="button" disabled={!line} onClick={() => accept(line)}>この行を採用</button>
    </div>
    {error && <p role="alert">書記素やルビなどを途中で切れません。範囲を選び直してください。</p>}
  </>
}

function RangePicker({ index, target, change }: { index: TargetIndex; target?: ReferenceTarget; change: Change }) {
  const parents = useMemo(() => rangeParents(index), [index])
  const [parent, setParent] = useState(target?.kind === 'range' ? target.parent : '')
  const current = target?.kind === 'range' ? target.parent : parent
  const source = parents.get(current)
  return <>
    <label>段落・通常セル
      <select value={source ? current : ''} onChange={event => { setParent(event.target.value); change() }}>
        <option value="" disabled>{parents.size ? '原文から選択' : '段落・通常セルがありません'}</option>
        {[...parents].map(([key, value]) => <option key={key} value={key}>{value.label}</option>)}
      </select>
    </label>
    {source && <TextRange key={current} index={index} parent={current} children={source.children} target={target} change={change} />}
  </>
}

function GridPicker({ index, table, kind, target, change, documentKey }: {
  documentKey?: string; index: TargetIndex; table: TableNode<true>; kind: GridKind; target?: ReferenceTarget; change: Change
}) {
  const grid = useMemo(() => pickerGrid(table), [table])
  const area = grid && target && targetBlocks(index, target) ? gridCoordinates(table, grid, target) : undefined
  const initial = (point?: number) => point === undefined ? '' : String(point + 1)
  const [coordinates, setCoordinates] = useState({ top: initial(area?.top), bottom: initial(area?.bottom),
    left: initial(area?.left), right: initial(area?.right) })
  const [proposal, propose] = useState<Proposal>()
  const [choosingEnd, setChoosingEnd] = useState(false)
  const [invalid, setInvalid] = useState(false)
  const [page, setPage] = useState(0)
  const [reading, setReading] = useState(false)
  const slots = useMemo(() => grid?.byRow.flat() ?? [], [grid])
  if (!grid || !grid.width || !grid.height) return <p role="alert">この表から範囲を選択できません。</p>
  const point = (s: string, max: number) => /^\d+$/.test(s) && +s >= 1 && +s <= max ? +s - 1 : undefined
  const intersects = (slot: TableSlot<RealTableCell<true>>, bounds?: GridArea) => !!bounds &&
    slot.row <= bounds.bottom && slot.row + slot.rowspan > bounds.top && slot.col <= bounds.right && slot.col + slot.colspan > bounds.left
  function update(next: typeof coordinates) {
    setCoordinates(next)
    propose(undefined)
    const top = point(next.top, grid!.height), left = point(next.left, grid!.width)
    const bottom = point(next.bottom, grid!.height), right = point(next.right, grid!.width)
    const result = kind === 'cell' ? top !== undefined && left !== undefined && cellTarget(table, top, left)
      : kind === 'row' ? top !== undefined && bottom !== undefined && rowTarget(table, Math.min(top, bottom), Math.max(top, bottom))
        : top !== undefined && bottom !== undefined && left !== undefined && right !== undefined &&
          rectTarget(table, { top: Math.min(top, bottom), bottom: Math.max(top, bottom), left: Math.min(left, right), right: Math.max(left, right) })
    if (!result) { change(); setInvalid(true); return }
    setInvalid(false)
    if ('expanded' in result) {
      if (result.expanded) { propose(result); change(); return }
      change(result.target)
    } else change(result)
  }
  function pick(slot: TableSlot<RealTableCell<true>>) {
    const r = String(slot.row + 1), c = String(slot.col + 1)
    const finish = choosingEnd && kind !== 'cell'
    update(finish ? { ...coordinates, bottom: String(slot.row + slot.rowspan), right: String(slot.col + slot.colspan) } :
      { top: r, left: c, bottom: String(slot.row + slot.rowspan), right: String(slot.col + slot.colspan) })
    setChoosingEnd(kind !== 'cell' && !finish)
  }
  function field(name: keyof typeof coordinates, label: string, max: number) {
    return <label>{label}<input type="number" min={1} max={max} value={coordinates[name]}
      onChange={event => { setChoosingEnd(false); update({ ...coordinates, [name]: event.target.value }) }} /></label>
  }
  function button(slot: TableSlot<RealTableCell<true>>) {
    const value = slot.cell.type === 'function_cell' ? 'ƒx ' + slot.cell.formula.source : inlineLabel(slot.cell.children) || '空欄'
    const label = `${slot.row + 1}行 ${slot.col + 1}列` + (slot.rowspan > 1 || slot.colspan > 1 ? `（結合 ${slot.rowspan}×${slot.colspan}）` : '')
    return <button type="button" key={slot.cell.key} aria-pressed={intersects(slot, proposal?.area ?? area)}
      aria-label={label + ' ' + value} onClick={() => pick(slot)}><small>{label}</small>{value}</button>
  }
  const paged = grid.width * grid.height > 400
  return <>
    <small>見出し行・列も含めて1から数えます。{kind === 'cell' ? '実セルを1つ選択してください。' :
      choosingEnd ? '終点を選択してください。' : '始点、終点の順に選択するか、番号を入力してください。'}</small>
    <div className="reference-numbers">
      {field('top', kind === 'cell' ? '行番号' : '開始行', grid.height)}
      {kind !== 'row' && field('left', kind === 'cell' ? '列番号' : '開始列', grid.width)}
    </div>
    {kind !== 'cell' && <div className="reference-numbers">
      {field('bottom', '終了行', grid.height)}
      {kind === 'rect' && field('right', '終了列', grid.width)}
    </div>}
    {paged && <div className="reference-choice-buttons">
      <button type="button" disabled={!page} onClick={() => setPage(page - 1)}>前のセル</button>
      <span aria-live="polite">{page * 80 + 1}〜{Math.min(slots.length, (page + 1) * 80)} / {slots.length}</span>
      <button type="button" disabled={(page + 1) * 80 >= slots.length} onClick={() => setPage(page + 1)}>次のセル</button>
    </div>}
    <div className="reference-grid-source" role="region" aria-label="表の原文" tabIndex={0}>
      {paged ? <div className="reference-grid-list">{slots.slice(page * 80, (page + 1) * 80).map(button)}</div> :
        <table><tbody>{grid.byRow.map((row, r) => <tr key={r}>
          {row.map(slot => <td key={slot.cell.key} rowSpan={slot.rowspan} colSpan={slot.colspan}>{button(slot)}</td>)}
        </tr>)}</tbody></table>}
    </div>
    <button type="button" aria-expanded={reading} onClick={() => setReading(!reading)}>
      {reading ? '表の表示を閉じる' : '表の表示を読む'}
    </button>
    {reading && <div className="reference-preview">
      <TargetPreview blocks={[table]} body={index.body} title="表全体の表示" documentKey={documentKey} />
    </div>}
    {invalid && <p role="alert">行・列番号と範囲の大きさを確認してください。</p>}
    {proposal ? <Expansion proposal={proposal} accept={() => {
      change(proposal.target)
      setCoordinates({ top: initial(proposal.area.top), bottom: initial(proposal.area.bottom),
        left: initial(proposal.area.left), right: initial(proposal.area.right) })
      propose(undefined)
      setChoosingEnd(false)
    }} /> : area && <p aria-live="polite">選択範囲　{gridAreaLabel(area)}</p>}
  </>
}

type PickerProps = { documentKey?: string; index: TargetIndex; kinds?: readonly Kind[] } & (
  | { forExport: true; preferResult: boolean; target?: ExportTarget; change: (target?: ExportTarget) => void }
  | { forExport?: false; target?: ReferenceTarget; change: Change }
)

export function ReferenceTargetPicker(props: PickerProps) {
  const { index, change, kinds, documentKey } = props
  const result = props.target?.kind === 'result' ? props.target : undefined
  const target = props.target?.kind === 'result' ? undefined : props.target
  const [choice, setChoice] = useState<ExportTarget['kind']>(props.target?.kind ??
    (props.forExport && props.preferResult ? 'result' : kinds?.[0] ?? 'blocks'))
  const kind = props.target?.kind ?? choice
  const gridKind = kind === 'row' || kind === 'rect' || kind === 'cell'
  const rows = [...index.rows.values()].filter(row => kind === 'blocks' ? !!row.parent
    : row.block.type === (kind === 'table' || gridKind ? 'table' : 'section'))
  const valid = props.target && targetBlocks(index, props.target)
  const first = target?.kind === 'blocks' ? target.keys[0] : target?.kind === 'range' ? target.parent
    : target && 'table' in target ? target.table : target?.key
  const [tableKey, setTableKey] = useState(first ?? '')
  const table = index.rows.get(target && 'table' in target ? target.table : tableKey)?.block
  const start = first ? index.rows.get(first) : undefined
  const ends = start ? rows.filter(row => row.parent === start.parent && row.index >= start.index && row.index < start.index + 128) : []
  return <>
    {(!kinds || kinds.length > 1) && <label>対象の種類
      <select value={kind} onChange={event => {
        const next = event.target.value as ExportTarget['kind']
        setChoice(next)
        if (start && next === 'blocks') change(rangeTarget(index, start.key))
        else if (start && (next === 'heading' || next === 'section') && start.block.type === 'section') change({ kind: next, key: start.key })
        else {
          if (start?.block.type === 'table') setTableKey(start.key)
          change()
        }
      }}>
        {Object.entries(targetLabels).filter(([value]) => value === 'result' ? props.forExport : !kinds || kinds.includes(value as Kind))
          .map(([value, label]) => <option key={value} value={value}>{label}</option>)}
      </select>
    </label>}
    {kind === 'result' ? <label>関数の出力
      <select value={valid && result ? result.output : ''} onChange={event => {
        const pair = index.outputs.get(event.target.value)
        if (props.forExport && pair) props.change({ kind: 'result', region: pair.region.key, output: pair.output.key })
      }}>
        <option value="" disabled>{index.outputs.size ? '出力を選択' : '本文関数がありません'}</option>
        {[...index.outputs.values()].map(({ region, output }) => <option key={output.key} value={output.key}>
          {region.name || '無名の領域'} › {output.name || '結果'}（{outputLabels[output.kind]}） · {region.key}
        </option>)}
      </select>
    </label> : kind === 'range' ? <RangePicker index={index} target={target} change={change} /> :
      <label>{kind === 'blocks' ? '開始ブロック' : kind === 'table' || gridKind ? '表' : '見出し'}
        <select value={gridKind ? table?.type === 'table' ? table.header.metadata.key : '' : valid ? first : ''} onChange={event => {
          const key = event.target.value
          if (gridKind) { setTableKey(key); change() }
          else if (kind === 'blocks') change(rangeTarget(index, key))
          else change({ kind, key })
        }}>
          <option value="" disabled>{rows.length ? '原文から選択' : '該当する対象がありません'}</option>
          {rows.map(row => <option key={row.key} value={row.key}>{rowLabel(row)}</option>)}
        </select>
      </label>}
    {props.target && !valid && <p role="alert">範囲が見つかりません。対象を選び直してください。</p>}
    {gridKind && table?.type === 'table' && <GridPicker key={kind + table.header.metadata.key} index={index}
      table={table} kind={kind} target={target} change={change} documentKey={documentKey} />}
    {valid && target?.kind === 'blocks' && <label>終了ブロック
      <select aria-label="終了ブロック" value={target.keys.at(-1)} onChange={event => change(rangeTarget(index, target.keys[0], event.target.value))}>
        {ends.map(row => <option key={row.key} value={row.key}>{rowLabel(row)}</option>)}
      </select>
      <small>同じ親の連続したブロックを最大128個まで選べます。現在 {target.keys.length} 個</small>
    </label>}
  </>
}
export function TargetPreview({ blocks, body, title, documentKey }: {
  blocks: BlockNode<true>[]; body: EditableBody; title: string; documentKey?: string
}) {
  const tabId = useId()
  return <>
    <strong>{title}</strong>
    <DocumentContent body={body} documentKey={documentKey} tabId={tabId} previewBlocks={blocks} />
  </>
}

type ExportProps = {
  body: EditableBody; documentKey?: string; state: EditorState; close: () => void; apply: (tr: Transaction) => void
}

function ExportForm({ body, documentKey, state, index, item, apply, close }: ExportProps & { index: TargetIndex; item?: DocumentExport }) {
  const [id] = useState(() => item?.id ?? newExportId())
  const [name, setName] = useState(item?.name ?? '')
  const { selection } = state
  const region = selection instanceof NodeSelection && isRegion(selection.node) ? readRegion(selection.node) : undefined
  const [target, setTarget] = useState<ExportTarget | undefined>(() => {
    if (item) return item.target
    if (!region) return selectionTarget(state)
    // A node selection identifies the entire region. Let the author choose
    // the result explicitly when the region has several expressions.
    if (region.outputs.length === 1) return { kind: 'result', region: region.key, output: region.outputs[0].key }
    return undefined
  })
  const [remove, setRemove] = useState(false)
  const [pickerVersion, resetPicker] = useState(0)
  const preview = useMemo(() => target && targetBlocks(index, target), [index, target])
  const full = !item && (body.metadata?.exports?.length ?? 0) >= 256
  const invalid = !validExportName(name)
  return <>
    <div className="reference-fields">
      {!remove && <>
        <label>表示名<input aria-label="表示名" autoFocus type="text" value={name} onChange={event => setName(event.target.value)} />
          <small>空白以外を含む1行、128文字まで</small></label>
        {full && <p role="alert">輸出は1文書256件までです。</p>}
        <CurrentSelection state={state} change={next => { setTarget(next); resetPicker(n => n + 1) }} />
        <ReferenceTargetPicker forExport preferResult={!!region} key={pickerVersion} index={index} target={target} documentKey={documentKey}
          change={setTarget} />
        <small>{item ? '変更後も輸出 ID を維持します。' : '文書の保存後に輸入できます。閲覧権限は変わりません。'}</small>
      </>}
      {remove && <p role="alert">「{item?.name}」の輸出を解除しますか？ 原文は残り、この輸出を使う輸入は参照できなくなります。</p>}
    </div>
    {preview && <div className="reference-preview">
      <TargetPreview blocks={preview} body={body} documentKey={documentKey} title="プレビュー" />
      <details><summary>保存する輸出指定</summary>
        <pre className="reference-saved-spec">{JSON.stringify({ id, name, target }, null, 2)}</pre>
      </details>
    </div>}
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
