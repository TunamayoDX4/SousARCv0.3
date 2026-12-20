import { useMemo, useRef, useState } from 'react'
import type { Command } from 'prosemirror-state'
import { dataPoint, locationLabel, referenceExpression, tableExpression,
  type Access, type Address, type SourceSlot } from '../functions/references.ts'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { inlineLabel, problemRange, tablesIn } from '../functions/values.ts'
import { FormulaContent, renderInline } from '../reader/DocumentContent.tsx'
import { isTableHeader, layoutTableRows } from '../reader/tableGrid.ts'
import type { TableNode } from '../reader/types.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { docToBody, readInline } from './adapter.ts'
import { applyFunction, type FunctionRequest } from './functionCells.ts'
import './formulaDialog.css'

type Table = TableNode<true>
type Insert = (snippet: string) => void

function tableName({ header: { metadata: { display_name, id, key } } }: Table, index: number, current: string) {
  return [key === current ? '現在の表' : '', display_name || `表 ${index + 1}`, id && `#${id}`, key].filter(Boolean).join('  ')
}

function CellPicker({ table, request, insert }: { table: Table; request: FunctionRequest; insert: Insert }) {
  const { header } = table
  const position = header.settings.header_position ?? 'none'
  const own = request.tableKey === header.metadata.key
  const grid = useMemo(() => layoutTableRows(table.body.rows, position), [table, position])
  const [selected, select] = useState<SourceSlot>()
  const [address, setAddress] = useState<Address>('index')
  const [access, setAccess] = useState<Access>('inner')
  const [page, setPage] = useState(0)
  // Do not expand merged spans into dense arrays, even in the picker.
  const pages = useMemo(() => grid.width * grid.height > 800 ? grid.byRow.flat() : null, [grid])
  const size = 80
  const expression = useMemo(() => selected && referenceExpression(header, grid, selected, request, address, access),
    [header, grid, selected, request, address, access])
  const isHeader = selected && isTableHeader(position, selected.row, selected.col)
  function pick(slot: SourceSlot) {
    const { cell } = slot
    const label = locationLabel(dataPoint(header, slot))
    const target = cell.key === request.cell.attrs.key
    const value = target ? '編集中' : cell.type === 'function_cell' ? 'ƒx ' + cell.formula.source :
      inlineLabel(cell.children) || '空欄'
    const sample = value.length > 80 ? value.slice(0, 80) + '…' : value
    return <button type="button" key={cell.key} aria-pressed={slot === selected} disabled={target}
      aria-label={label + ' ' + sample} onClick={() => select(slot)} title={label + '　' + sample}>
      {pages && <small>{label}</small>}{sample}
    </button>
  }
  return <>
    {!grid.width || !grid.height ? <p>この表にはセルがありません。</p> :
      pages ? <>
        <div className="formula-page">
          <button type="button" disabled={!page} onClick={() => setPage(page - 1)}>前へ</button>
          {page * size + 1}〜{Math.min(pages.length, (page + 1) * size)} / {pages.length}
          <button type="button" disabled={(page + 1) * size >= pages.length} onClick={() => setPage(page + 1)}>次へ</button>
        </div>
        <div className="formula-slots formula-slots-list">{pages.slice(page * size, (page + 1) * size).map(pick)}</div>
      </> : <div className="formula-slots">
        <table aria-label="参照するセル"><tbody>{grid.byRow.map((row, index) => <tr key={index}>
          {row.map(slot => {
            const Tag = isTableHeader(position, slot.row, slot.col) ? 'th' : 'td'
            return <Tag key={slot.cell.key} colSpan={slot.colspan} rowSpan={slot.rowspan}>{pick(slot)}</Tag>
          })}
        </tr>)}</tbody></table>
      </div>}
    <p>{selected ? locationLabel(dataPoint(header, selected)) : '表から参照するセルを選択してください。'}</p>
    <div className="formula-fields">
      <label>指定方法
        <select value={isHeader ? 'index' : address} disabled={isHeader} onChange={e => setAddress(e.target.value as Address)}>
          <option value="index">行・列番号</option>
          {position !== 'none' && <option value="name">見出し名</option>}
          {own && <option value="offset">相対位置</option>}
        </select>
      </label>
      <label>取り出し方
        <select value={access} onChange={e => setAccess(e.target.value as Access)}>
          <option value="inner">内容（装飾を保持）</option><option value="text">文字列</option><option value="number">数値</option>
        </select>
      </label>
    </div>
    <div className="formula-reference">
      <code>{expression ?? (selected ? '見出し名を使えません。番号で指定してください。' : '')}</code>
      <button type="button" disabled={!expression} onClick={() => expression && insert(expression)}>式に挿入</button>
    </div>
  </>
}

function ReferencePicker({ tables, request, insert }: { tables: Table[]; request: FunctionRequest; insert: Insert }) {
  const [key, setKey] = useState(request.tableKey)
  const table = tables.find(item => item.header.metadata.key === key)!
  const ref = tableExpression(key, request.tableKey)
  return <section className="formula-picker" aria-label="セル参照">
    <label>参照する表
      <select value={key} onChange={e => setKey(e.target.value)}>
        {tables.map((t, i) => <option key={t.header.metadata.key} value={t.header.metadata.key}>
          {tableName(t, i, request.tableKey)}
        </option>)}
      </select>
    </label>
    <CellPicker key={key} table={table} request={request} insert={insert} />
    <div className="formula-shortcuts">
      <span>表の大きさ</span>
      <button type="button" onClick={() => insert(`row_count(${ref})`)}>行数</button>
      <button type="button" onClick={() => insert(`column_count(${ref})`)}>列数</button>
    </div>
  </section>
}

export function FormulaDialog({ request, close, apply }: {
  request: FunctionRequest; close: () => void; apply: (command: Command) => void
}) {
  const body = useMemo(() => docToBody(request.state.doc), [request])
  const tables = useMemo(() => tablesIn(body), [body])
  const owner = tables.find(t => t.header.metadata.key === request.tableKey)!
  const [source, setSource] = useState(request.source ?? '')
  const input = useRef<HTMLTextAreaElement>(null)
  const composing = useRef(false)
  const key: string = request.cell.attrs.key
  const preview = useFormulaResults(source.trim() ? body : undefined, key, source)
  const result = preview.results?.[key]
  const error = result?.kind === 'error' ? problemRange(source, result) : null
  const invalid = !result || !!error || request.source === source
  const replacing = request.source === undefined && request.cell.content.size > 0

  function insert(snippet: string) {
    const field = input.current!
    field.setRangeText(snippet, field.selectionStart, field.selectionEnd, 'end')
    setSource(field.value)
    field.focus()
  }

  return <WindowWidget title={request.source === undefined ? '関数セルに切り替え' : '式を編集'} mode="modal"
    className="formula-window" onClose={close}>
    <form className="formula-form" onSubmit={event => {
      event.preventDefault()
      if (!invalid && !composing.current) apply(applyFunction(source))
    }} onCompositionStart={() => { composing.current = true }} onCompositionEnd={() => { composing.current = false }}
    onKeyDown={event => {
      if (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) {
        if (event.key === 'Escape' || event.key === 'Enter') event.preventDefault()
      } else if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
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
          {replacing && <div>置き換える内容<div className="formula-output">{renderInline(readInline(request.cell))}</div></div>}
          <div aria-live="polite">プレビュー
            <div className="formula-output">{source.trim() ? <FormulaContent cellKey={key} evaluation={preview} /> : '式を入力してください。'}</div>
            {error && <button type="button" className="formula-problem" onClick={() => {
              input.current!.focus()
              input.current!.setSelectionRange(error.start, error.end)
            }}>{error.character}文字目を確認</button>}
          </div>
        </div>
      </section>
      <ReferencePicker tables={tables} request={request} insert={insert} />
      <div className="formula-actions">
        <button type="button" onClick={close}>キャンセル</button>
        <button type="submit" disabled={invalid}>{replacing ? '内容を置き換えて確定' : '確定'}</button>
      </div>
    </form>
  </WindowWidget>
}
