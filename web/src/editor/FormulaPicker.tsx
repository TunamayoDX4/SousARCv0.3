import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { cellLabel, dataPoint, locationLabel, referenceExpression, type Access, type Address, type Inputs, type SourceSlot } from '../functions/references.ts'
import { aggregateExpression, coordinate, hasNames, intersects, lookupExpression, pickerTable,
  type Aggregate, type Argument, type Axis, type By, type Corners, type Draft, type Lookup,
  type PickerTable, type Scope } from '../functions/tableExpressions.ts'
import { isTableHeader } from '../reader/tableGrid.ts'
import type { EditableBody, TableNode } from '../reader/types.ts'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { outputSample } from '../functions/values.ts'
import { useReferences } from '../references/ReferenceView.tsx'
import { outputLabels, resultExpression, type BodyFunction } from './functionRegion.ts'
import type { FunctionRequest } from './functionCells.ts'

type Table = TableNode<true>
type Insert = (snippet: string) => void
// An empty table key cannot match an authored table, so the shared cell helpers
// always emit absolute table references and never offer relative coordinates.
const bodyTarget = { tableKey: '', slot: { row: 0, col: 0, rowspan: 1, colspan: 1 } }
type PickerTarget = FunctionRequest | typeof bodyTarget
type Sources = { tables: Table[]; request: PickerTarget }
type PickerProps = { table: PickerTable; insert: Insert; tableSelect: (reset: () => void) => ReactNode }
type SlotTest = (slot: SourceSlot) => boolean

// Keep the original slots stable as input values arrive.
function useInputs(slots: SourceSlot[]) {
  const client = useReferences()?.client
  const [last, setLast] = useState<{ client: typeof client; slots: SourceSlot[]; inputs: Inputs }>()
  useEffect(() => {
    setLast(undefined)
    if (!client) return
    const stops: (() => void)[] = []
    for (const { cell } of slots) {
      if (cell.type !== 'table_cell') continue
      for (const node of cell.children) {
        if (node.type !== 'inline_reference') continue
        stops.push(client.subscribe(null, node, true, value => {
          setLast(previous => {
            const inputs = new Map(previous?.inputs)
            if (value && value !== 'failed' && !value.issue && value.inlines) inputs.set(node.key, value.inlines)
            else inputs.delete(node.key)
            return { client, slots, inputs }
          })
        }))
      }
    }
    return () => { for (const stop of stops) stop() }
  }, [client, slots])
  return last && last.client === client && last.slots === slots ? last.inputs : undefined
}

function usePickerTable(source: Table | undefined, request: PickerTarget) {
  const table = useMemo(() => source && pickerTable(source, request), [source, request])
  // Check uniqueness across the entire header axis, even on other picker pages.
  const headers = useMemo(() => {
    if (!table) return []
    const position = table.header.settings.header_position
    if (position === 'first_row') return table.grid.byRow[0] ?? []
    if (position === 'first_column') return table.grid.byRow.flatMap(([cell]) => cell?.col === 0 ? [cell] : [])
    return []
  }, [table])
  const inputs = useInputs(headers)
  return table && { ...table, inputs }
}

function TableSelect({ tables, request, label, value, change }: Sources & {
  label: string; value: string; change: (key: string) => void
}) {
  return <label>{label}
    <select value={value} onChange={e => change(e.target.value)}>
      {tables.map(({ header: { metadata: { display_name, id, key } } }, i) =>
        <option key={key} value={key}>
          {[key === request.tableKey ? '現在の表' : '', display_name || `表 ${i + 1}`, id && `#${id}`, key].filter(Boolean).join('  ')}
        </option>)}
    </select>
  </label>
}

function Slots({ table, selected, disabled, pick }: {
  table: PickerTable; selected: SlotTest; disabled: SlotTest; pick: (slot: SourceSlot) => void
}) {
  const { header, grid, target } = table
  const position = header.settings.header_position ?? 'none'
  const [page, setPage] = useState(0)
  const afterSlots = useRef<HTMLDivElement>(null)
  const pages = useMemo(() => grid.width * grid.height > 800 ? grid.byRow.flat() : null, [grid])
  const size = 80
  const visible = useMemo(() => pages ? pages.slice(page * size, (page + 1) * size) : grid.byRow.flat(), [grid, pages, page])
  const data = useMemo(() => visible.filter(slot => !isTableHeader(position, slot.row, slot.col)), [visible, position])
  const inputs = useInputs(data)
  function button(slot: SourceSlot) {
    const { cell } = slot
    const point = dataPoint(header, slot)
    const label = locationLabel(point)
    const editing = target && target.row === point.row && target.col === point.col
    const values = isTableHeader(position, slot.row, slot.col) ? table.inputs : inputs
    const value = editing ? '編集中' : cell.type === 'function_cell' ? 'ƒx ' + cell.formula.source :
      (cellLabel(cell.children, values) ?? '［参照］') || '空欄'
    const sample = value.length > 80 ? value.slice(0, 80) + '…' : value
    return <button type="button" key={cell.key} aria-pressed={selected(slot)} disabled={disabled(slot)}
      aria-label={label + ' ' + sample} onClick={() => pick(slot)} title={label + '　' + sample}>
      {pages && <small>{label}</small>}{sample}
    </button>
  }
  if (!grid.width || !grid.height) return <p>この表にはセルがありません。</p>
  return <>
    <button className="formula-skip" type="button" onClick={() => afterSlots.current?.focus()}>セル一覧をスキップ</button>
    {pages ? <>
      <div className="formula-page">
        <button type="button" disabled={!page} onClick={() => setPage(page - 1)}>前へ</button>
        <span aria-live="polite">{page * size + 1}〜{Math.min(pages.length, (page + 1) * size)} / {pages.length}</span>
        <button type="button" disabled={(page + 1) * size >= pages.length} onClick={() => setPage(page + 1)}>次へ</button>
      </div>
      <div key={page} className="formula-slots formula-slots-list">{visible.map(button)}</div>
    </> : <div className="formula-slots">
      <table aria-label="参照するセル"><tbody>{grid.byRow.map((row, index) => <tr key={index}>
        {row.map(slot => {
          const Tag = isTableHeader(position, slot.row, slot.col) ? 'th' : 'td'
          return <Tag key={slot.cell.key} colSpan={slot.colspan} rowSpan={slot.rowspan}>{button(slot)}</Tag>
        })}
      </tr>)}</tbody></table>
    </div>}
    <div ref={afterSlots} tabIndex={-1} className="formula-after-slots" />
  </>
}

function Snippet({ expression, message, insert }: Draft & { insert: Insert }) {
  return <div className="formula-reference">
    <code aria-live="polite">{expression || message}</code>
    <button type="button" disabled={!expression} onClick={() => expression && insert(expression)}>式に挿入</button>
  </div>
}

function AccessSelect({ value, change }: { value: Access; change: (access: Access) => void }) {
  return <label>取り出し方
    <select value={value} onChange={e => change(e.target.value as Access)}>
      <option value="inner">内容（装飾を保持）</option><option value="text">文字列</option><option value="number">数値</option>
    </select>
  </label>
}

function CellPicker({ table, request, insert, tableSelect }: PickerProps & { request: PickerTarget }) {
  const { header, grid, ref, target } = table
  const position = header.settings.header_position ?? 'none'
  const [selected, select] = useState<SourceSlot>()
  const [address, setAddress] = useState<Address>('index')
  const [access, setAccess] = useState<Access>('inner')
  const expression = selected && referenceExpression(header, grid, selected, request, address, access, table.inputs)
  const isHeader = selected && isTableHeader(position, selected.row, selected.col)
  return <>
    {tableSelect(() => { select(undefined); setAddress('index') })}
    <Slots key={ref} table={table} selected={slot => slot === selected} pick={select}
      disabled={slot => 'cell' in request && slot.cell.key === request.cell.attrs.key} />
    <p>{selected ? locationLabel(dataPoint(header, selected)) : '表から参照するセルを選択してください。'}</p>
    <div className="formula-fields">
      <label>指定方法
        <select value={isHeader ? 'index' : address} disabled={isHeader} onChange={e => setAddress(e.target.value as Address)}>
          <option value="index">行・列番号</option>
          {position !== 'none' && <option value="name">見出し名</option>}
          {target && <option value="offset">相対位置</option>}
        </select>
      </label>
      <AccessSelect value={access} change={setAccess} />
    </div>
    <Snippet insert={insert} expression={expression ?? undefined}
      message={selected ? '見出し名を使えません。番号で指定してください。' : ''} />
    <div className="formula-shortcuts">
      <span>表の大きさ</span>
      <button type="button" onClick={() => insert(`row_count(${ref})`)}>行数</button>
      <button type="button" onClick={() => insert(`column_count(${ref})`)}>列数</button>
    </div>
  </>
}

function IndexField({ label, value, limit, change }: {
  label: string; value: string; limit: number; change: (value: string) => void
}) {
  return <label>{label}
    <input inputMode="numeric" value={value} placeholder={limit > 0 ? `0〜${limit - 1}` : 'なし'}
      aria-invalid={!!value && coordinate(value, limit) === undefined} onChange={e => change(e.target.value)} />
  </label>
}

function PickPrompt({ message, reset }: { message: string; reset: () => void }) {
  return <div className="formula-shortcuts">
    <span aria-live="polite">{message}</span>
    <button type="button" onClick={reset}>選び直す</button>
  </div>
}

function ArgumentField({ label, value, change, access = 'text', clear }: {
  label: string; value?: Argument; change: (value: Argument) => void; access?: Access; clear?: () => void
}) {
  const type = access === 'text' ? '文字列' : access === 'number' ? '数値' : '内容'
  return <div className="formula-fields">
    <label>{label}の指定
      <select value={value?.kind ?? 'none'} onChange={e => e.target.value === 'none' ? clear?.() : change({
        kind: e.target.value as Argument['kind'], value: '',
      })}>
        {clear && <option value="none">代替なし</option>}
        {access === 'text' && <><option value="text">文字列</option><option value="empty">空文字</option></>}
        <option value="expression">{type}を返す式</option>
      </select>
    </label>
    {value && value.kind !== 'empty' && <label>{label}
      <textarea rows={value.value.includes('\n') ? 2 : 1} value={value.value} placeholder={value.kind === 'text' ? '引用符は不要' :
        access === 'number' ? '例　0' : `例　cell_offset(0, -1).${access}()`}
        onChange={e => change({ ...value, value: e.target.value })} />
    </label>}
  </div>
}

// The search term can come from a different table than the search line.
// Keep its selector independent, and insert a live .text() reference.
function TermReference({ tables, request, change }: Sources & { change: (term: Argument) => void }) {
  const [open, setOpen] = useState(false)
  const [key, setKey] = useState(request.tableKey || tables[0]?.header.metadata.key)
  const trigger = useRef<HTMLButtonElement>(null)
  const table = usePickerTable(open ? tables.find(t => t.header.metadata.key === key) : undefined, request)
  return <>
    <div className="formula-shortcuts">
      <button type="button" aria-expanded={open} ref={trigger} onClick={() => setOpen(!open)}>
        {open ? '検索語のセル選択を閉じる' : '検索語をセルから選ぶ'}
      </button>
    </div>
    {table && <div className="formula-term" role="group" aria-label="検索語の参照先">
      <TableSelect label="検索語を読む表" tables={tables} request={request} value={key} change={setKey} />
      <Slots key={key} table={table} disabled={slot => 'cell' in request && slot.cell.key === request.cell.attrs.key}
        selected={() => false} pick={slot => {
          const value = referenceExpression(table.header, table.grid, slot, request, 'index', 'text')
          if (!value) return
          change({ kind: 'expression', value })
          setOpen(false)
          trigger.current?.focus()
        }} />
    </div>}
  </>
}

const blankPositions = { search: '', result: '', searchBy: 'index', resultBy: 'index' } as const

function LookupPicker({ table, insert, tables, request, tableSelect }: PickerProps & Sources) {
  const [options, setOptions] = useState<Lookup>({
    direction: 'row', ...blankPositions,
    term: { kind: 'text', value: '' }, match: 'exact', duplicates: 'first', access: 'text',
  })
  function update(change: Partial<Lookup>) { setOptions({ ...options, ...change }) }
  const { direction, search, result, searchBy, resultBy, term, match, duplicates, access, fallback } = options
  const axis = direction === 'row' ? 'column' : 'row'
  const label = axis === 'column' ? '列' : '行'
  const limit = axis === 'column' ? table.cols : table.rows
  const names = hasNames(table, axis)
  const rowNames = direction === 'column' && table.header.settings.header_position === 'first_row'
  const byRowName = searchBy === 'row_name' || resultBy === 'row_name'
  const nameCells = useMemo(() => byRowName
    ? table.grid.byRow.flatMap(([first]) => first?.col === 0 && first.row > 0 ? [first] : [])
    : [], [table.grid, byRowName])
  const inputs = useInputs(nameCells)
  const from = coordinate(search, limit), to = coordinate(result, limit)
  function index(slot: SourceSlot) {
    const point = dataPoint(table.header, slot)
    return axis === 'column' ? point.col : point.row
  }
  function pick(slot: SourceSlot) {
    const value = String(index(slot))
    update(from === undefined || to !== undefined ? { search: value, result: '' } : { result: value })
  }
  return <>
    {tableSelect(() => update(blankPositions))}
    <label>検索方向
      <select value={direction} onChange={e => update({ direction: e.target.value as Axis, ...blankPositions })}>
        <option value="row">行を探す（上から下）</option><option value="column">列を探す（左から右）</option>
      </select>
    </label>
    <PickPrompt reset={() => update({ search: '', result: '' })}
      message={from === undefined ? `検索する${label}を選択してください。` : to === undefined ?
        `結果を取り出す${label}を選択してください。` : `検索${label} ${from} → 結果${label} ${to}`} />
    <Slots key={table.ref} table={table} pick={pick} disabled={slot => index(slot) < 0}
      selected={slot => {
        const start = index(slot)
        const end = start + (axis === 'column' ? slot.colspan : slot.rowspan)
        return (from !== undefined && from >= start && from < end) || (to !== undefined && to >= start && to < end)
      }} />
    <div className="formula-fields">
      <IndexField label={`検索${label}番号`} value={search} limit={limit} change={search => update({ search })} />
      <IndexField label={`結果${label}番号`} value={result} limit={limit} change={result => update({ result })} />
    </div>
    <div className="formula-fields">
      {(names || rowNames) && <label>検索{label}の指定
        <select value={searchBy} onChange={e => update({ searchBy: e.target.value as Lookup['searchBy'] })}>
          <option value="index">番号</option>{names && <option value="name">見出し名</option>}
          {rowNames && <option value="row_name">行名（先頭列）</option>}
        </select>
      </label>}
      <label>結果{label}の指定
        <select value={resultBy} onChange={e => update({ resultBy: e.target.value as Lookup['resultBy'] })}>
          <option value="index">番号</option>{names && <option value="name">見出し名</option>}
          {rowNames && <option value="row_name">行名（先頭列）</option>}
          <option value="offset">検索{label}からの差</option>
        </select>
      </label>
    </div>
    <ArgumentField label="検索語" value={term} change={term => update({ term })} />
    <TermReference tables={tables} request={request} change={term => update({ term })} />
    <div className="formula-fields">
      <label>照合方法
        <select value={match} onChange={e => update({ match: e.target.value as Lookup['match'] })}>
          <option value="exact">完全一致</option><option value="prefix">前方一致</option>
          <option value="regex">正規表現</option>
        </select>
      </label>
      <label>複数一致時
        <select value={duplicates} onChange={e => update({ duplicates: e.target.value as Lookup['duplicates'] })}>
          <option value="first">先頭を使う</option><option value="unique">一意のみ（重複はエラー）</option>
        </select>
      </label>
    </div>
    {match === 'regex' && <p>検索語に正規表現を1,024文字以内で入力してください。全体に一致させる例　^1[0-9]$</p>}
    <AccessSelect value={access} change={access => update({ access, fallback: undefined })} />
    <ArgumentField label="未一致時の代替" value={fallback} access={access}
      change={fallback => update({ fallback })} clear={() => update({ fallback: undefined })} />
    <Snippet insert={insert} {...lookupExpression(byRowName ? { ...table, inputs } : table, options)} />
  </>
}

const operations: Record<Aggregate, string> = {
  sum: '合計', average: '平均', min: '最小値', max: '最大値', count: '数値の件数', counta: '空でない件数',
}
const blank: Corners = { row: '', col: '', endRow: '', endCol: '' }

function AggregatePicker({ table, insert, tableSelect, list }: PickerProps & { list: boolean }) {
  const [operation, setOperation] = useState<Aggregate>('sum')
  const [scope, setScope] = useState<Scope>('column')
  const [corners, setCorners] = useState(blank)
  const [by, setBy] = useState<By>('index')
  const { header, rows, cols, target } = table
  const dynamic = scope === 'above' || scope === 'left'
  const draft = aggregateExpression(table, operation, scope, corners, by)
  // The validated column argument is identical for sum and list_of.
  if (list && draft.expression) draft.expression = draft.expression.replace(/^sum\(/, 'list_of(')
  const { area } = draft
  const row = coordinate(corners.row, rows), col = coordinate(corners.col, cols)
  const second = scope === 'range' && row !== undefined && col !== undefined &&
    (!corners.endRow || !corners.endCol)
  const highlight = area ?? (second ? { top: row, bottom: row, left: col, right: col } : undefined)

  function pick(slot: SourceSlot) {
    const point = dataPoint(header, slot)
    setCorners(second ? { ...corners, endRow: String(point.row), endCol: String(point.col) } :
      { ...blank, row: String(point.row), col: String(point.col) })
  }
  function field(key: keyof Corners, label: string, limit: number) {
    return <IndexField label={label} value={corners[key]} limit={limit}
      change={value => setCorners({ ...corners, [key]: value })} />
  }
  function changeScope(next: Scope) {
    setScope(next)
    setCorners(blank)
    setBy('index')
  }
  return <>
    {tableSelect(() => changeScope(dynamic ? 'column' : scope))}
    {!list && <div className="formula-fields">
      <label>集計方法
        <select value={operation} onChange={e => setOperation(e.target.value as Aggregate)}>
          {Object.entries(operations).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
        </select>
      </label>
      <label>集計範囲
        <select value={scope} onChange={e => changeScope(e.target.value as Scope)}>
          <option value="column">列全体</option><option value="row">行全体</option><option value="range">矩形</option>
          {target && <><option value="above">同じ列の先頭からこのセルの直前まで</option>
            <option value="left">同じ行の先頭からこのセルの直前まで</option></>}
        </select>
      </label>
    </div>}
    {!dynamic && <PickPrompt message={area ? '表から新しい範囲を選べます。' : list ? '一覧にする列のセルを選択してください。' : scope === 'range' ?
      (second ? '反対の角を選択してください。' : '矩形の角を1つ選択してください。') :
      `集計する${scope === 'column' ? '列' : '行'}のセルを選択してください。`} reset={() => setCorners(blank)} />}
    <Slots key={table.ref} table={table} pick={pick} disabled={slot => dynamic ||
      isTableHeader(header.settings.header_position ?? 'none', slot.row, slot.col)}
      selected={slot => !!highlight && intersects(highlight, { ...slot, ...dataPoint(header, slot) })} />
    {!dynamic && <div className="formula-fields">
      {scope !== 'column' && field('row', scope === 'range' ? '始点の行番号' : '行番号', rows)}
      {scope !== 'row' && field('col', scope === 'range' ? '始点の列番号' : '列番号', cols)}
      {scope !== 'range' && hasNames(table, scope) && <label>指定方法
        <select value={by} onChange={e => setBy(e.target.value as By)}>
          <option value="index">番号</option><option value="name">見出し名</option>
        </select>
      </label>}
    </div>}
    {scope === 'range' && <div className="formula-fields">
      {field('endRow', '終点の行番号', rows)}{field('endCol', '終点の列番号', cols)}
    </div>}
    {area && <p aria-live="polite">範囲　({area.top}, {area.left}) 〜 ({area.bottom}, {area.right})</p>}
    {list ? <p>見出しを除き、列の上から順に箇条書きにします。空欄も1項目になります。</p> :
      <p>見出しは除きます。結合セルは一部でも範囲に入れば1回だけ集計します。</p>}
    <Snippet insert={insert} {...draft} />
  </>
}

type Outputs = { body: EditableBody; paths: ReadonlyMap<string, string>; regions: BodyFunction[]; current: string; block: boolean }

function OutputPicker({ body, paths, regions, current, block, insert }: Outputs & { insert: Insert }) {
  const [key, setKey] = useState('')
  const options = regions.flatMap((region, index) => region.outputs.filter(output => output.key !== current)
    .map(output => ({ region, output, index })))
  const selected = options.find(item => item.output.key === key)
  const allowed = selected && (block || selected.output.kind !== 'blocks')
  const values = useFormulaResults(options.length ? body : undefined)
  return options.length ? <>
    <label>使う出力
      <select value={key} onChange={event => setKey(event.target.value)}>
        <option value="">出力を選択してください</option>
        {options.map(({ region, output, index }) => <option key={output.key} value={output.key}
          disabled={!block && output.kind === 'blocks'}>
          {region.name || `領域 ${index + 1}`} › {output.name || '結果'}　{outputLabels[output.kind]}　
          {values.failed ? '計算不可' : values.placementIssues?.[output.key] ? '配置の上限超過' :
            outputSample(values.results?.[output.key])} · {paths.get(region.key)} · {region.key}
        </option>)}
      </select>
    </label>
    {selected && <p className="formula-sample">{selected.output.formula.source.slice(0, 120)}</p>}
    <Snippet insert={insert} expression={allowed ? resultExpression(selected.region, selected.output) : undefined} />
    <p>名前を変えても同じ出力を使います。ブロック列はブロック関数でのみ使用できます。</p>
  </> : <p>この文書にほかの出力がありません。</p>
}

const modes = ['セル参照', '条件検索', '集計', '箇条書き', '出力を使う'] as const

export function FormulaPicker({ tables, request = bodyTarget, insert, regions, current, block, body, paths }: Outputs & {
  tables: Table[]; request?: PickerTarget; insert: Insert
}) {
  const [key, setKey] = useState(request.tableKey || tables[0]?.header.metadata.key)
  const [mode, setMode] = useState<typeof modes[number]>(tables.length ? 'セル参照' : '出力を使う')
  const table = usePickerTable(tables.find(t => t.header.metadata.key === key), request)
  function tableSelect(reset: () => void) {
    return <TableSelect label="参照する表" tables={tables} request={request} value={key}
      change={next => { setKey(next); reset() }} />
  }
  const picker = table && { table, insert, tableSelect }
  return <section className="formula-picker" aria-label={mode}>
    <div className="formula-modes" role="group" aria-label="入力支援">
      {modes.map(name => (name !== '箇条書き' || block) && <button key={name} type="button" aria-pressed={mode === name}
        disabled={!tables.length && name !== '出力を使う'} onClick={() => setMode(name)}>{name}</button>)}
    </div>
    {mode === '出力を使う' ? <OutputPicker regions={regions} current={current} block={block} insert={insert} body={body} paths={paths} /> :
      !picker ? <p>この文書には表がありません。</p> :
      mode === 'セル参照' ? <CellPicker {...picker} request={request} /> :
      mode === '条件検索' ? <LookupPicker {...picker} tables={tables} request={request} /> :
        <AggregatePicker key={mode} {...picker} list={mode === '箇条書き'} />}
  </section>
}
