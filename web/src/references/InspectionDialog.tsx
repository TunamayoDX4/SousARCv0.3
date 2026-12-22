import { useEffect, useId, useRef, useState } from 'react'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { readerRoutes } from '../reader/api.ts'
import { ReaderHttpError } from '../reader/http.ts'
import { readResource } from '../reader/useResource.ts'
import { confirmInspectionLocation, formulaLocation, referenceHealth, referenceUsages, usageLocation,
  type HealthItem, type HealthPage, type HealthQuery, type InspectionLocation, type OpenInspection,
  type UsageItem, type UsagePage, type UsageQuery } from './inspection.ts'
import { watchSources } from './observations.ts'
import type { DocumentExport } from './types.ts'
import './inspectionDialog.css'

type Props = { close: () => void; open: OpenInspection } & (
  | { document: string; book?: never }
  | { book: string; document?: never }
)
type Filter = { kind?: UsageItem['kind']; export_id?: string }
type Options = { definitions: DocumentExport[]; exports: UsagePage['exports'] }
type Ready = { page: UsagePage | HealthPage; filter: Filter; options?: Options }

const kindLabels = { import: '輸入', retrieve: '取寄', index: '目次', snippet: 'スニペット', formula: '関数', link: '本文リンク' }
const categoryLabels = { broken: '参照切れなど', formula: '計算エラー', empty: '空', unchecked: '未確認' }
const targetLabels = { heading: '見出し', section: '節全体', table: '表', blocks: '連続ブロック',
  row: '行', rect: '矩形', cell: 'セル', range: '文中の範囲' }

function conflict(error: unknown) {
  return error instanceof ReaderHttpError && error.status === 409
}
function denied(error: unknown) {
  return error instanceof ReaderHttpError && [401, 403, 404].includes(error.status)
}

function filterValue(filter: Filter) {
  return filter.export_id ?? filter.kind ?? ''
}

function exportLabel(id: string, options?: Options) {
  const definition = options?.definitions.find(item => item.id === id)
  return definition ? definition.name : '輸出定義なし（解除済みなど）'
}

function LocationActions({ location, open, label }: {
  location: InspectionLocation; open: (location: InspectionLocation, edit: boolean) => void; label: string
}) {
  const description = useId()
  return <div className="inspection-location">
    <strong id={description + '-title'}>{location.title || '無題'}</strong>
    <small id={description}>保存版 {location.revision} ・ 節 {location.anchor} ・ {location.kind === 'formula' ? '出力' : location.kind === 'link' ? 'リンク' : '参照'} {location.key}</small>
    <div className="inspection-actions">
      <button type="button" aria-describedby={description + '-title ' + description} onClick={() => open(location, false)}>{label}を開く</button>
      <button type="button" aria-describedby={description + '-title ' + description} onClick={() => open(location, true)}>{label}を編集</button>
    </div>
  </div>
}

export function InspectionDialog(props: Props) {
  const { book, document: sourceDocument, close, open } = props
  const [ready, setReady] = useState<Ready | null>(null)
  const [limit, setLimit] = useState(50)
  const [problem, setProblem] = useState('')
  const [notice, setNotice] = useState('')
  const [pending, setPending] = useState(true)
  const progress = useRef<HTMLDivElement>(null)
  const current = useRef<AbortController | null>(null)
  const expired = useRef(false)
  const title = book !== undefined ? '参照の健全性' : '参照元'

  function request() {
    if (expired.current) return
    current.current?.abort()
    const controller = new AbortController()
    current.current = controller
    const status = progress.current
    if (status?.closest('dialog')?.contains(document.activeElement)) status.focus({ preventScroll: true })
    setReady(null)
    setProblem('')
    setPending(true)
    return controller.signal
  }

  function failure(error: unknown, signal: AbortSignal) {
    if (signal.aborted) return
    setPending(false)
    setProblem(denied(error) ? '一覧または選択した箇所を利用できません。'
      : '一覧を確認できませんでした。もう一度取得してください。')
  }

  async function fetchPage(filter: Filter, offset: number, size: number, version: string | undefined, signal: AbortSignal) {
    const paging = { offset, limit: size, ...(version && { version }) }
    return book !== undefined ? referenceHealth({ book, ...paging } satisfies HealthQuery, signal)
      : referenceUsages({ document: sourceDocument!, ...filter, ...paging } satisfies UsageQuery, signal)
  }

  async function load(offset: number, size: number, filter: Filter = {}, previous?: Ready, reason = '') {
    const signal = request()
    if (!signal) return
    setLimit(size)
    setNotice(reason)
    try {
      let page = await fetchPage(previous ? filter : {}, offset, size, previous?.page.version, signal)
      let options = previous?.options
      if ('exports' in page && !options) {
        // The unfiltered results include ids which have no surviving definition.
        // Read the saved definitions and confirm the list's version again afterwards.
        const body = await readResource('document', readerRoutes.document(sourceDocument!), signal)
        options = { definitions: body?.metadata?.exports ?? [], exports: page.exports }
        if (filter.export_id && !options.definitions.some(item => item.id === filter.export_id)
          && !options.exports.some(item => item.export_id === filter.export_id)) filter = {}
        page = await fetchPage(filter, offset, size, page.version, signal)
      }
      if (!signal.aborted) {
        setReady({ page, filter, options })
        setPending(false)
      }
    } catch (error) {
      if (signal.aborted) return
      if (conflict(error) && !reason) {
        void load(0, size, {}, undefined, '一覧の版が変わったため、先頭から再取得します。')
      } else failure(error, signal)
    }
  }

  useEffect(() => {
    expired.current = false
    void load(0, 50)
    function expire() {
      expired.current = true
      current.current?.abort()
      setReady(null)
      setPending(false)
      setNotice('')
      setProblem('セッションが終了しました。')
    }
    window.addEventListener('sousarc-session-expired', expire)
    return () => {
      current.current?.abort()
      window.removeEventListener('sousarc-session-expired', expire)
    }
  }, [book, sourceDocument])

  useEffect(() => {
    if (!ready) return
    const known = new Set([sourceDocument ?? book, ...ready.page.items.flatMap(item =>
      'category' in item && item.source ? [item.document, item.source.document] : [item.document])])
    return watchSources((key, version) => {
      if (version || !known.has(key)) return
      current.current?.abort()
      setReady(null)
      setNotice('')
      setPending(false)
      setProblem('一覧または選択した箇所を利用できません。')
    })
  }, [book, sourceDocument, ready])

  async function navigate(location: InspectionLocation, edit: boolean) {
    if (!ready) return
    const { page, filter } = ready
    const signal = request()
    if (!signal) return
    setNotice('')
    try {
      const entry = await confirmInspectionLocation(location, edit,
        () => readResource('documentHeader', readerRoutes.documentHeader(location.document), signal),
        () => fetchPage(filter, page.offset, page.limit, page.version, signal), signal)
      close()
      open(entry, location, edit)
    } catch (error) {
      if (signal.aborted) return
      if (conflict(error)) void load(0, limit, {}, undefined, '一覧の版が変わりました。移動先を選び直してください。')
      else failure(error, signal)
    }
  }

  const page = ready?.page
  const options = ready?.options
  const ids = options ? [...new Set([...options.definitions.map(item => item.id), ...options.exports.map(item => item.export_id)])] : []
  return <WindowWidget mode="modal" title={title} className="inspection-dialog" onClose={close}>
    <p>サーバーに保存済みの原文を対象にします。未保存の下書きは反映されません。</p>
    {book !== undefined && <p>本文の内部リンク、参照、関数を検査します。問題箇所を編集し、保存後に再検査してください。</p>}
    <div className="inspection-actions">
      <button type="button" disabled={pending || expired.current} onClick={() => void load(0, limit, ready?.filter)}>
        {book !== undefined ? '再検査' : '再取得'}
      </button>
      <label>1ページの件数
        <select value={limit} disabled={pending || expired.current} onChange={event => void load(0, Number(event.target.value), ready?.filter, ready ?? undefined)}>
          {[10, 25, 50, 100].map(size => <option key={size}>{size}</option>)}
        </select>
      </label>
    </div>
    <div ref={progress} tabIndex={-1}>
      {notice && !problem && <p role="status">{notice}</p>}
      {pending && <p role="status">{book !== undefined ? '検査中…' : '取得中…'}</p>}
      {problem && <p role="alert">{problem}</p>}
      {page && ('exports' in page
        ? <p role="status">{page.documents}文書・{page.total}か所（輸入 {page.imports}、取寄 {page.retrieves}）</p>
        : <p role="status">対象 {page.documents}文書 ・ 検出 {page.total}件 ・ 未検査 {page.unchecked}文書</p>)}
    </div>
    {ready && page && <section aria-label={title + 'の結果'}>
      {'exports' in page ? <>
        <label className="inspection-filter">絞り込み
          <select value={filterValue(ready.filter)} onChange={event => {
            const value = event.target.value
            const filter: Filter = value === 'import' || value === 'retrieve' ? { kind: value } : value ? { export_id: value, kind: 'import' } : {}
            void load(0, limit, filter, ready)
          }}>
            <option value="">すべて</option><option value="import">輸入すべて</option><option value="retrieve">取寄</option>
            {ids.map(id => <option key={id} value={id}>{exportLabel(id, options)}（{id}）・{options?.exports.find(item => item.export_id === id)?.total ?? 0}か所</option>)}
          </select>
        </label>
        {!page.total && <p>保存済みの利用箇所はありません。</p>}
        <ol className="inspection-list">
          {page.items.map(item => <li key={item.document + '/' + item.key}>
            <div>{item.kind === 'import' ? <>輸入 ・ {exportLabel(item.export_id, options)} <small>{item.export_id}</small></>
              : <>取寄 ・ {targetLabels[item.target_kind]} <small>{item.target_key}</small></>}</div>
            <small>この文書内の該当箇所 {item.document_total}件</small>
            <LocationActions location={usageLocation(item)} open={navigate} label="利用箇所" />
          </li>)}
        </ol>
      </> : <>
        {page.total > 0 && <p>このページの内訳　{Object.entries(categoryLabels).map(([category, label]) =>
          label + ' ' + page.items.filter(item => item.category === category).length + '件').join(' ・ ')}</p>}
        {page.unchecked > 0 && <p>上限などにより検査を完了できなかった文書があります。</p>}
        {!page.total && <p>{page.unchecked ? '検査済みの範囲に検出項目はありません。' : '検出項目はありません。'}</p>}
        <ol className="inspection-list">
          {page.items.map((item: HealthItem, index) => <li key={item.document + '/' + item.key + '/' + index}>
            <strong className="inspection-category" data-category={item.category}>{categoryLabels[item.category]} ・ {kindLabels[item.kind]}</strong>
            <p>{item.message}</p>
            <LocationActions location={item} open={navigate} label="問題箇所" />
            {item.source && (item.source.document !== item.document || item.source.cell !== item.key) && <div className="inspection-source">
              <span>計算の修正先（元の式）</span>
              <LocationActions location={formulaLocation(item)!} open={navigate} label="元の式" />
            </div>}
          </li>)}
        </ol>
      </>}
      {page.total > 0 && <nav className="inspection-actions" aria-label="一覧のページ">
        <button type="button" disabled={!page.offset} onClick={() => void load(Math.max(0, page.offset - page.limit), limit, ready.filter, ready)}>前へ</button>
        <span>{page.offset + 1}〜{page.offset + page.items.length} / {page.total}件</span>
        <button type="button" disabled={page.offset + page.items.length >= page.total}
          onClick={() => void load(page.offset + page.items.length, limit, ready.filter, ready)}>次へ</button>
      </nav>}
    </section>}
  </WindowWidget>
}
