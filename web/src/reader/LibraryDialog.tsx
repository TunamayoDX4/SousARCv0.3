import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { creationDescriptions } from '../descriptions.ts'
import { WindowWidget } from '../widgets/WindowWidget'
import { DocumentCreationForm, emptyMetadata, type DocumentMetadata } from './DocumentCreationForm'
import { ReaderHttpError } from './api.ts'
import { libraryCommand, type LibraryCommand, type LibraryResult } from './libraryApi.ts'
import type { LibraryCreateKind, MenuTarget } from './documentMenu.ts'
import type { OpenLinkedEntry } from './useDocumentLinkNavigation.ts'

export type LibraryWrite = Extract<LibraryCommand, { request_id: string }>
export type LibraryDialogRequest =
  | { kind: 'create'; type: LibraryCreateKind; target: MenuTarget }
  | { kind: 'delete'; key: string; title: string }
  | { kind: 'trash'; workshop: string }
  | { kind: 'paste'; command: LibraryWrite }
  | { kind: 'link'; url: string }

export function libraryProblem(error: unknown) {
  if (error instanceof ReaderHttpError) {
    switch (error.status) {
      case 400: case 422: return '入力内容または操作の対象を確認してください。'
      case 401: case 403: return 'この操作を行う権限がありません。'
      case 404: return '対象の文書が見つかりません。'
      case 409: return '文書の状態またはIDが競合しています。最新の状態を確認してください。'
    }
  }
  return '通信に失敗しました。'
}

function Modal({ title, close, busy, children }: { title: string; close: () => void; busy: boolean; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const dialog = ref.current!
    dialog.showModal()
    return () => dialog.close()
  }, [])
  return <dialog ref={ref} className="reader-library-dialog" aria-label={title}
    onCancel={event => { event.preventDefault(); if (!busy) close() }}>
    <h2>{title}</h2>
    {children}
    <button type="button" disabled={busy} onClick={close}>閉じる</button>
  </dialog>
}

export function CopyLinkDialog({ url, close }: { url: string; close: () => void }) {
  return <Modal title="リンクのコピー" close={close} busy={false}>
    <label>コピー用の文書 URL<input readOnly value={url} autoFocus
      onFocus={event => event.currentTarget.select()} /></label>
  </Modal>
}

function createCommand(request: Extract<LibraryDialogRequest, { kind: 'create' }>, metadata: DocumentMetadata): LibraryWrite {
  const { title, id } = metadata
  const request_id = crypto.randomUUID()
  if (request.type === 'WorkShop') return { action: 'create_workshop', title, id, request_id }
  const common = { title, id: id || null, request_id, workshop_key: request.target.workshop!.key,
    ...creationDescriptions(metadata) }
  return request.type === 'Book' ? { action: 'create_book', ...common } :
    { action: 'create_tag', book_key: request.target.book?.key ?? null, ...common }
}
export type Applied = (command: LibraryWrite, result: LibraryResult, signal: AbortSignal) => Promise<void>

export function LibraryDialog({ request, close, applied, onOpenLink }: {
  request: LibraryDialogRequest; close: () => void; applied: Applied; onOpenLink?: OpenLinkedEntry
}) {
  const [metadata, setMetadata] = useState(emptyMetadata)
  const [review, setReview] = useState<LibraryResult>()
  const [readError, setReadError] = useState('')
  const [attempt, setAttempt] = useState(0)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [retry, setRetry] = useState(false)
  const pending = useRef<{ command: LibraryWrite; receipt?: LibraryResult } | null>(null)
  const inFlight = useRef(false)
  const lifetime = useRef<AbortController | null>(null)
  useLayoutEffect(() => {
    const controller = new AbortController()
    lifetime.current = controller
    return () => controller.abort()
  }, [])

  useEffect(() => {
    const command = request.kind === 'trash' ? { action: 'list_deleted', workshop_key: request.workshop } as const
      : request.kind === 'delete' ? { action: 'check_delete', key: request.key } as const : null
    if (!command) return
    const controller = new AbortController()
    void libraryCommand(command, controller.signal).then(value => {
      if (!controller.signal.aborted) setReview(value)
    }, err => { if (!controller.signal.aborted) setReadError(libraryProblem(err)) })
    return () => controller.abort()
  }, [request, attempt])

  function reread() {
    setReadError('')
    setError('')
    setReview(undefined)
    setAttempt(n => n + 1)
  }

  async function write(command: LibraryWrite) {
    const signal = lifetime.current!.signal
    if (inFlight.current || signal.aborted) return
    inFlight.current = true
    const job = pending.current ?? { command }
    pending.current = job
    setBusy(true)
    setRetry(false)
    setError('')
    try {
      job.receipt ??= await libraryCommand(job.command, signal)
      if (signal.aborted) return
      await applied(job.command, job.receipt, signal)
      if (signal.aborted) return
      pending.current = null
      if (request.kind === 'trash') reread()
      else close()
    } catch (err) {
      if (signal.aborted) return
      if (job.receipt) {
        setError('操作は完了しました。文書一覧を再取得してください。')
        setRetry(true)
      } else if (!(err instanceof ReaderHttpError) || err.status >= 500 || err.status === 408) {
        setError('操作の結果を確認できません。同じ要求で再試行できます。')
        setRetry(true)
      } else {
        pending.current = null
        const message = libraryProblem(err)
        if (request.kind === 'trash' || request.kind === 'delete') {
          setReview(undefined)
          setReadError(message)
        } else setError(message)
      }
    } finally {
      inFlight.current = false
      if (!signal.aborted) setBusy(false)
    }
  }

  // Paste has already been authorized by the menu action. Keep its request identity across retries.
  useEffect(() => {
    if (request.kind !== 'paste') return
    // A discarded Strict Mode mount must not dispatch a write.
    const signal = lifetime.current!.signal
    queueMicrotask(() => { if (!signal.aborted) void write(request.command) })
  }, [request])

  if (request.kind === 'link') return <CopyLinkDialog url={request.url} close={close} />
  const heading = request.kind === 'create' ? '新規' + request.type + 'の作成' :
    request.kind === 'delete' ? '削除の確認' : request.kind === 'trash' ? '削除済み文書' :
    '貼付け'
  if (request.kind === 'create') {
    const workshop = request.type === 'WorkShop'
    const destination = !workshop && request.target.workshop
      ? [request.target.workshop.title, request.type === 'Tag' ? request.target.book?.title : undefined].filter(Boolean).join(' / ')
      : undefined
    const cancel = () => { if (!inFlight.current) close() }
    return <WindowWidget title={heading} mode="modal" className="reader-document-creation" onClose={cancel} closeDisabled={busy}>
      <DocumentCreationForm value={metadata} change={setMetadata} workshop={workshop} destination={destination}
        disabled={busy || retry} closeDisabled={busy} onOpenLink={onOpenLink} cancel={cancel}
        create={value => { if (!pending.current) void write(createCommand(request, value)) }} />
      {busy && <p role="status">処理中…</p>}
      {error && <p role="alert">{error}</p>}
      {retry && <button type="button" onClick={() => { if (pending.current) void write(pending.current.command) }}>再試行</button>}
    </WindowWidget>
  }
  return <Modal title={heading} close={close} busy={busy}>
    {(request.kind === 'delete' || request.kind === 'trash') && !review && !readError && <p role="status">読み込み中…</p>}
    {request.kind === 'delete' && review && <>
      <p>「{request.title}」と配下の文書、合計{review.count}件を削除しますか？</p>
      <button type="button" disabled={busy || retry} onClick={() => void write({
        action: 'delete', key: request.key, revision: review.revision, request_id: crypto.randomUUID(),
      })}>削除</button>
    </>}
    {request.kind === 'trash' && review && (review.deleted.length ? <ul>{review.deleted.map(({ entry, count }) => <li key={entry.key}>
      <span>{entry.title}（{count}件）</span>
      <button type="button" disabled={busy || retry} aria-label={entry.title + 'を復元'} onClick={() => void write({
        action: 'restore', key: entry.key, revision: review.revision, request_id: crypto.randomUUID(),
      })}>復元</button>
    </li>)}</ul> : <p>削除済み文書はありません。</p>)}
    {busy && <p role="status">処理中…</p>}
    {readError && <><p role="alert">{readError}</p><button type="button" onClick={reread}>再読み込み</button></>}
    {error && <p role="alert">{error}</p>}
    {retry && <button type="button" onClick={() => { if (pending.current) void write(pending.current.command) }}>再試行</button>}
  </Modal>
}
