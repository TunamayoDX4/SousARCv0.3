import { useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react'
import { getEditorSession } from '../editor/session.ts'
import { WindowWidget } from '../widgets/WindowWidget'
import { ReaderHttpError } from './api.ts'
import type { TransferRequest } from './documentMenu.ts'
import type { ReaderTab } from './tabs.ts'
import { affectedDocuments, destinationProblem, downloadDocuments, editProblem, extensions, kinds } from './transfer.ts'
import { applyUpload, cancelUpload, downloadFile, prepareDownload, previewUpload, transferProblem, uploadFile,
  type Applied, type ApplyRequest, type Decision, type Preview, type Upload } from './transferApi.ts'
import { TransferPreview } from './TransferPreview'
import type { Entry, Tree } from './types.ts'
import './transfer.css'

type Editors = { owner: string; tabs: ReaderTab[] }
type Destination = Extract<TransferRequest, { kind: 'upload' }>

function useEditGuard({ owner, tabs }: Editors, keys: ReadonlySet<string>) {
  const sessions = useMemo(() => tabs.flatMap(({ editor }) => editor
    ? [{ entry: editor.entry, session: getEditorSession(owner, editor) }] : []), [owner, tabs])
  function subscribe(notify: () => void) {
    const subscriptions = sessions.map(({ session }) => session.subscribe(notify))
    return () => subscriptions.forEach(unsubscribe => unsubscribe())
  }
  function check() {
    for (const { entry, session } of sessions) {
      if (!keys.has(entry.key)) continue
      const problem = editProblem(session.getSnapshot())
      if (problem) return '「' + entry.title + '」　' + problem
    }
    return ''
  }
  return { problem: useSyncExternalStore(subscribe, check), check }
}

function useOperation() {
  const current = useRef<AbortController | null>(null)
  useLayoutEffect(() => () => current.current?.abort(), [])
  function start() {
    current.current?.abort()
    current.current = new AbortController()
    return current.current.signal
  }
  return { controller: current, start }
}

function DownloadDialog({ entry, tree, editors, close, notice }: {
  entry: Entry; tree?: Tree; editors: Editors; close: () => void; notice: (text: string) => void
}) {
  const [include, setInclude] = useState(false)
  const [busy, setBusy] = useState(false)
  const [problem, setProblem] = useState('')
  const job = useOperation()
  const documents = useMemo(() => downloadDocuments(entry, tree, include), [entry, tree, include])
  const guard = useEditGuard(editors, documents)
  async function download() {
    if (job.controller.current || guard.check()) return
    const signal = job.start()
    setBusy(true)
    setProblem('')
    try {
      const data = await prepareDownload(entry.key, include, signal)
      const file = await downloadFile(data.id, signal)
      signal.throwIfAborted()
      const link = document.createElement('a')
      const url = URL.createObjectURL(file)
      link.href = url
      link.download = data.filename
      link.click()
      window.setTimeout(() => URL.revokeObjectURL(url), 30000)
      notice([data.filename + ' のダウンロードを開始しました。', 'Page ' + data.pages + '件・Tag ' + data.tags +
        '件・画像 ' + data.images + '件', ...data.warnings].join(' '))
      close()
    } catch (error) {
      if (!signal.aborted) setProblem(transferProblem(error))
    } finally {
      if (!signal.aborted) {
        job.controller.current = null
        setBusy(false)
      }
    }
  }

  const detail = {
    book: '配下の全 Page と Book タグを含めます。',
    page: '配下の全 Page と使用中の Book タグを含めます。',
    tag: 'このタグだけを保存します。',
  }
  return <WindowWidget mode="modal" className="reader-transfer" title="ダウンロード" onClose={close}>
    <div className="transfer-body">
      <strong>{kinds[entry.kind]} ・ {entry.title}</strong>
      <p>保存済みの文書を SSDF 形式（{extensions[entry.kind]}）でダウンロードします。{detail[entry.kind]}</p>
      {entry.kind !== 'tag' && <label><input type="checkbox" disabled={busy} checked={include}
        onChange={event => setInclude(event.target.checked)} />Workshop タグを含める</label>}
      {busy && <p role="status">ファイルを準備しています…</p>}
      {(guard.problem || problem) && <p role="alert">{guard.problem || problem}</p>}
    </div>
    <div className="transfer-footer">
      <button type="button" onClick={close}>キャンセル</button>
      <button type="button" disabled={busy || !!guard.problem} onClick={download}>ダウンロード</button>
    </div>
  </WindowWidget>
}

type Options = { reflect: boolean; decisions: Map<string, Decision> }
const defaults: Options = { reflect: false, decisions: new Map() }

function UploadDialog({ destination, editors, close, applied }: {
  destination: Destination; editors: Editors; close: () => void; applied: (result: Applied, sourceId: number) => void
}) {
  const { entry, workshop } = destination
  const [upload, setUpload] = useState<Upload>()
  const [file, setFile] = useState<File>()
  const [options, setOptions] = useState(defaults)
  const [preview, setPreview] = useState<Preview>()
  const [busy, setBusy] = useState<'upload' | 'preview' | 'apply'>()
  const [problem, setProblem] = useState('')
  const [retry, setRetry] = useState<ApplyRequest>()
  const applying = useRef(false)
  const job = useOperation()
  const { reflect, decisions } = options
  const affected = useMemo(() => preview ? affectedDocuments(preview, decisions) : new Set<string>(), [preview, decisions])
  const guard = useEditGuard(editors, affected)
  const locked = busy === 'apply' || !!retry
  const wrongTarget = upload && destinationProblem(upload.root, entry)
  const plan = preview?.plan_id

  function releaseFile() {
    job.controller.current?.abort()
    if (upload && !retry) void cancelUpload(upload.id).catch(() => { /* 一時ファイルは期限切れで破棄される。 */ })
  }
  function cancel() {
    if (applying.current) return
    releaseFile()
    close()
  }

  // 設定を変更した瞬間に以前のプランを無効化する。再評価中も選択欄とフォーカスを維持する。
  async function evaluate(file: Upload, next: Options, reset = false) {
    const signal = job.start()
    setOptions(next)
    setPreview(previous => reset || !previous ? undefined : { ...previous, plan_id: null })
    setBusy('preview')
    setProblem('')
    try {
      const result = await previewUpload(file.id, {
        workshop_key: workshop.key, target_key: entry?.key ?? null,
        reflect_workshop_tags: next.reflect, decisions: [...next.decisions.values()],
      }, signal)
      if (!signal.aborted) setPreview(result)
    } catch (error) {
      if (!signal.aborted) setProblem(transferProblem(error))
    } finally {
      if (!signal.aborted) setBusy(undefined)
    }
  }

  async function selectFile(file: File) {
    releaseFile()
    const signal = job.start()
    setFile(file)
    setUpload(undefined)
    setPreview(undefined)
    setOptions(defaults)
    setBusy('upload')
    setProblem('')
    try {
      const data = await uploadFile(file, signal)
      if (signal.aborted) return
      setUpload(data)
      if (destinationProblem(data.root, entry)) setBusy(undefined)
      else await evaluate(data, defaults)
    } catch (error) {
      if (!signal.aborted) {
        setProblem(transferProblem(error))
        setBusy(undefined)
      }
    }
  }

  async function apply() {
    if (!upload || !plan || busy || applying.current || guard.check()) return
    applying.current = true
    const signal = job.start()
    const command = retry ?? { plan_id: plan, request_id: crypto.randomUUID() }
    setBusy('apply')
    setProblem('')
    try {
      const result = await applyUpload(upload.id, command, signal)
      if (!signal.aborted) applied(result, destination.sourceId)
    } catch (error) {
      if (signal.aborted) return
      applying.current = false
      if (!(error instanceof ReaderHttpError) || error.status >= 500 || [408, 429].includes(error.status)) {
        setRetry(command)
        setProblem('適用結果を確認できません。もう一度「適用」を押すと同じ要求で結果を確認できます。')
      } else {
        setRetry(undefined)
        setPreview(undefined)
        if (error.status === 409) {
          setOptions({ ...defaults, reflect })
          setProblem(transferProblem(error) + ' 再プレビューで最新の内容を確認し、反映方法を選び直してください。')
        } else setProblem(transferProblem(error))
      }
      setBusy(undefined)
    }
  }

  const warnings = new Set([...(upload?.warnings ?? []), ...(preview?.warnings ?? [])])
  const hint = !entry ? 'Book（.sarcbook）または Workshop タグ（.sarctag）'
    : entry.kind === 'book' ? 'Page（.sarcpage）または Book タグ（.sarctag）' : 'Page（.sarcpage）'
  const status = busy === 'upload' ? 'ファイルを確認しています…' : busy === 'preview' ? 'プレビューを更新しています…'
    : busy === 'apply' ? '適用しています…' : plan ? '適用できます。' : preview ? '未解決の項目があります。' : ''
  return <WindowWidget mode="modal" className={'reader-transfer' + (preview ? ' transfer-wide' : '')}
    title="アップロード" onClose={cancel} closeDisabled={busy === 'apply'}>
    <div className="transfer-body">
      <strong>追加先　{workshop.title}{entry && ' / ' + entry.title}</strong>
      <label>{hint}
        <input type="file" aria-label="文書ファイル" accept=".sarcbook,.sarcpage,.sarctag" disabled={locked}
          onChange={event => {
            const file = event.target.files?.[0]
            if (file) void selectFile(file)
          }} />
      </label>
      {upload && <>
        <p>{kinds[upload.root.kind]} ・ {upload.root.title}　Page {upload.pages}件・Tag {upload.tags}件・画像 {upload.images}件</p>
        {wrongTarget ? <p role="alert">{wrongTarget}</p> : upload.root.kind !== 'tag' && <>
          <label><input type="checkbox" checked={reflect} disabled={locked}
            onChange={event => void evaluate(upload, { ...defaults, reflect: event.target.checked }, true)} />Workshop タグを反映する</label>
          <small>オフの場合、同梱の Workshop タグ（{upload.workshop_tags}件）は Book タグになります。切り替えると選択をリセットします。</small>
        </>}
        {!!warnings.size && <ul className="transfer-warnings">{[...warnings].map(text => <li key={text}>{text}</li>)}</ul>}
        {preview && <TransferPreview preview={preview} decisions={decisions} locked={locked}
          update={decision => void evaluate(upload, { reflect, decisions: new Map(decisions).set(decision.source, decision) })} />}
      </>}
    </div>
    <div className="transfer-footer">
      {problem ? <p role="alert">{problem}</p> : guard.problem ? <p role="alert">{guard.problem}</p> : <span role="status">{status}</span>}
      {problem && file && !upload && <button type="button" onClick={() => void selectFile(file)}>再試行</button>}
      {problem && upload && !locked && <>
        <button type="button" onClick={() => void evaluate(upload, options, true)}>再プレビュー</button>
        {!!decisions.size && <button type="button" onClick={() => void evaluate(upload, { ...defaults, reflect }, true)}>選択をリセット</button>}
      </>}
      <button type="button" disabled={busy === 'apply'} onClick={cancel}>キャンセル</button>
      <button type="button" disabled={!!busy || !plan || !!guard.problem} onClick={apply}>適用</button>
    </div>
  </WindowWidget>
}

export function TransferDialog({ request, tree, editors, close, notice, applied }: {
  request: TransferRequest; tree?: Tree; editors: Editors; close: () => void; notice: (text: string) => void
  applied: (result: Applied, sourceId: number) => void
}) {
  return request.kind === 'download'
    ? <DownloadDialog entry={request.entry} tree={tree} editors={editors} close={close} notice={notice} />
    : <UploadDialog destination={request} editors={editors} close={close} applied={applied} />
}
