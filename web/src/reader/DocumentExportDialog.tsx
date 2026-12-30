import { useMemo, useState } from 'react'
import { WindowWidget } from '../widgets/WindowWidget'
import { readerRoutes } from './api.ts'
import { exportDocuments, exportFilename, exportProblem, exportSelection, maxDocuments, moveDocument,
  type Diagnostic, type Resolution } from './documentExport.ts'
import type { ExportTarget } from './documentMenu.ts'
import { ResourceStatus } from './ResourceStatus'
import { kinds } from './transfer.ts'
import { groupEntries } from './tree.ts'
import { treeOrder } from './treeSelection.ts'
import type { Entry } from './types.ts'
import { useResource } from './useResource'
import { saveDownload, useEditGuard, useOperation, type Editors } from './useTransfer.ts'
import './transfer.css'
import './document-export.css'

type Props = { target: ExportTarget; editors: Editors; close: () => void; notice: (message: string) => void }

export function DocumentExportDialog(props: Props) {
  const { result, retry } = useResource('tree', readerRoutes.tree(props.target.workshop.key))
  return <WindowWidget mode="modal" className="reader-transfer document-export" title="Markdown 一括出力" onClose={props.close}>
    {result.phase === 'ready' ? <ExportOptions {...props} entries={result.value.entries} />
      : <div className="transfer-body">
        <ResourceStatus phase={result.phase} name="文書ツリー" retry={retry} />
        <button type="button" onClick={props.close}>キャンセル</button>
      </div>}
  </WindowWidget>
}

function label(entry: Entry) {
  return kinds[entry.kind] + ' ・ ' + entry.title + (entry.id ? '（' + entry.id + '）' : '')
}

const issueLabels = new Map([
  ['unavailable', '参照先を利用できません'], ['missing_export', '輸出が見つかりません'],
  ['missing_target', '参照範囲が見つかりません'], ['cycle', '参照が循環しています'],
  ['limit', '参照の展開上限を超えました'], ['empty', '表示する内容がありません'],
  ['formula', '式を計算できません'], ['incompatible', '参照の種類が挿入先と一致しません'],
  ['reselect', '範囲を再選択してください'],
])

function ExportOptions({ target, editors, close, notice, entries }: Props & { entries: Entry[] }) {
  const { entry, workshop } = target
  const order = useMemo(() => treeOrder(groupEntries(entries)), [entries])
  const roots = useMemo(() => order.filter(row => row.kind !== 'tag'), [order])
  const [individual, setIndividual] = useState(!entry || entry.kind === 'tag')
  const [root, setRoot] = useState(entry && entry.kind !== 'tag' ? entry.key : '')
  const [keys, setKeys] = useState(() => entry && entries.some(row => row.key === entry.key) ? [entry.key] : [])
  const [filter, setFilter] = useState('')
  const [resolution, setResolution] = useState<Resolution>('resolved')
  const [strict, setStrict] = useState(false)
  const [busy, setBusy] = useState(false)
  const [problem, setProblem] = useState('')
  const [diagnostics, setDiagnostics] = useState<Diagnostic[]>([])
  const job = useOperation()
  const selection = individual ? { keys } : { root }
  const selected = exportSelection(order, selection)
  const included = new Set(selected.map(row => row.key))
  const guard = useEditGuard(editors, included)
  const tooMany = selected.length > maxDocuments
  const disabled = busy || !selected.length || tooMany || !!guard.problem
  const query = filter.trim().toLowerCase()
  const matches = individual && query ? order.filter(row => label(row).toLowerCase().includes(query)) : order
  function clearFeedback() {
    setProblem('')
    setDiagnostics([])
  }
  function remove(key: string) {
    setKeys(keys.filter(item => item !== key))
  }
  async function download() {
    if (disabled || job.controller.current || guard.check()) return
    const signal = job.start()
    setBusy(true)
    clearFeedback()
    try {
      const result = await exportDocuments({ ...selection, resolution, strict: resolution === 'resolved' && strict }, signal)
      signal.throwIfAborted()
      if (!('file' in result)) {
        setDiagnostics(result.diagnostics)
        return
      }
      if (guard.check()) return
      const name = exportFilename(selected[0].title)
      saveDownload(result.file, name)
      notice(name + ' のダウンロードを開始しました。文書 ' + result.count + '件・診断 ' + result.diagnostics + '件' +
        (result.diagnostics ? '。詳細は ZIP 内の manifest.json を確認してください。' : ''))
      close()
    } catch (error) {
      if (!signal.aborted) setProblem(exportProblem(error))
    } finally {
      if (!signal.aborted) {
        job.controller.current = null
        setBusy(false)
      }
    }
  }

  return <>
    <div className="transfer-body">
      <strong>{workshop.title}</strong>
      <p>保存済みの文書を Markdown と出力一覧（manifest.json）にまとめます。画像は代替文と説明で出力します。</p>
      <fieldset className="transfer-review" disabled={busy} onChange={clearFeedback}>
        <legend>出力対象</legend>
        <div className="transfer-options">
          <label><input type="radio" name="range" checked={!individual} disabled={!roots.length}
            onChange={() => setIndividual(false)} />起点と配下の Page</label>
          <label><input type="radio" name="range" checked={individual}
            onChange={() => setIndividual(true)} />個別に選択</label>
        </div>
        {individual ? <label>文書を絞り込む
          <input type="text" placeholder="タイトル・ID・種類" value={filter} onChange={event => setFilter(event.target.value)} />
        </label> : <label>起点
          <select value={root} onChange={event => setRoot(event.target.value)}>
            <option value="">Book または Page を選択</option>
            {roots.map(row => <option key={row.key} value={row.key}>{label(row)}</option>)}
          </select>
        </label>}
        <div className="export-lists">
          {individual && <section>
            <h3>文書一覧</h3>
            <div className="export-choices">
              {!matches.length && <p>該当する文書はありません。</p>}
              {matches.map(row => <label key={row.key}>
                <input type="checkbox" checked={included.has(row.key)} onChange={event =>
                  event.target.checked ? setKeys([...keys, row.key]) : remove(row.key)} />{label(row)}
              </label>)}
            </div>
          </section>}
          <section>
            <h3>出力順</h3>
            <ol aria-label="出力順">
              {selected.map((row, index) => <li key={row.key}>
                <div>
                  <span>{label(row)}</span>
                  {individual && <>
                    <button type="button" aria-label={row.title + 'を上へ'} disabled={!index}
                      onClick={() => { clearFeedback(); setKeys(moveDocument(keys, index, -1)) }}>↑</button>
                    <button type="button" aria-label={row.title + 'を下へ'} disabled={index === keys.length - 1}
                      onClick={() => { clearFeedback(); setKeys(moveDocument(keys, index, 1)) }}>↓</button>
                    <button type="button" aria-label={row.title + 'を除外'} onClick={() => { clearFeedback(); remove(row.key) }}>×</button>
                  </>}
                </div>
              </li>)}
            </ol>
            {!selected.length && <p>出力する文書を選択してください。</p>}
          </section>
        </div>
      </fieldset>
      <fieldset className="transfer-resolution" disabled={busy} onChange={clearFeedback}>
        <legend>出力内容</legend>
        <div className="transfer-options">
          <label><input type="radio" name="resolution" checked={resolution === 'resolved'}
            onChange={() => setResolution('resolved')} />解決済み（計算と参照を反映）</label>
          <label><input type="radio" name="resolution" checked={resolution === 'source'}
            onChange={() => setResolution('source')} />原文（式と参照位置を表示・JSON 付き）</label>
        </div>
        <label><input type="checkbox" disabled={resolution === 'source'} checked={resolution === 'resolved' && strict}
          onChange={event => setStrict(event.target.checked)} />診断がある場合は出力を中止</label>
      </fieldset>
      {diagnostics.length > 0 && <div role="alert">
        診断があるため出力を中止しました。
        <ul>{diagnostics.map(({ key, node_handle, issue }, index) =>
          <li key={index}>
            {selected.find(row => row.key === key)?.title ?? key} ・ ノード {node_handle} ・ {
              issueLabels.has(issue) ? issueLabels.get(issue) + '（' + issue + '）' : '文書の内容を確認してください。'
            }
          </li>)}</ul>
      </div>}
    </div>
    <div className="transfer-footer">
      {guard.problem || problem || tooMany
        ? <p role="alert">{guard.problem || problem || '出力対象を ' + maxDocuments + '件以内に減らしてください。'}</p>
        : <p role="status">{busy ? 'ZIP を準備しています…' : '出力対象 ' + selected.length + '件 / 最大 ' + maxDocuments + '件'}</p>}
      <button type="button" onClick={close}>キャンセル</button>
      <button type="button" disabled={disabled} onClick={download}>ZIP をダウンロード</button>
    </div>
  </>
}
