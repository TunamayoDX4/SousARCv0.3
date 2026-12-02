import { useLayoutEffect, useRef, useState } from 'react'
import { openDraftStore, type DraftStore } from '../editor/draftStore.ts'
import { EditorInputError } from '../editor/editorApi.ts'
import {
  forgetPageCreation, PageCreationStorageError, preparePageCreation, readPageCreation, submitPageCreation, type PageCreation,
} from '../editor/pageCreation.ts'
import { listCreateDrafts, reopenCreateDraft } from '../editor/session.ts'
import { WindowWidget } from '../widgets/WindowWidget'
import { ReaderHttpError } from './api.ts'
import { DocumentCreationForm, emptyMetadata, type DocumentMetadata } from './DocumentCreationForm'
import { libraryProblem } from './LibraryDialog'
import type { EditorTarget, Entry, SaveReceipt } from './types.ts'
import type { OpenLinkedEntry } from './useDocumentLinkNavigation.ts'

function definiteRejection(error: unknown) {
  return error instanceof EditorInputError || (error instanceof ReaderHttpError
    && error.status >= 400 && error.status < 500 && ![408, 429].includes(error.status))
}

function metadataFrom({ command: { payload } }: PageCreation): DocumentMetadata {
  return {
    title: payload.title, id: payload.id ?? '', short_summary: payload.short_summary ?? '',
    overview_markdown: payload.overview_markdown ?? '',
  }
}

export function PageCreationDialog({ owner, parent, close, onCreated, onRestore, onOpenLink }: {
  owner: string
  parent: Entry
  close: () => void
  onCreated: (receipt: SaveReceipt, sessionId: string, forget: () => Promise<void>) => void
  onRestore: (target: EditorTarget) => void
  onOpenLink: OpenLinkedEntry
}) {
  const [metadata, setMetadata] = useState(emptyMetadata)
  const [pending, setPending] = useState<PageCreation | null>(null)
  const [candidates, setCandidates] = useState<Awaited<ReturnType<typeof listCreateDrafts>>>([])
  const [store, setStore] = useState<DraftStore>()
  const [attempt, setAttempt] = useState(0)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const lifetime = useRef<AbortController>(null)
  const inFlight = useRef(false)
  function cancel() { if (!inFlight.current) close() }
  useLayoutEffect(() => {
    const controller = new AbortController()
    lifetime.current = controller
    const signal = controller.signal
    function clear(event: Event) {
      if ((event as CustomEvent<string>).detail === owner) controller.abort()
    }
    window.addEventListener('sousarc-drafts-cleared', clear, { signal })
    void openDraftStore(owner).then(async opened => {
      signal.throwIfAborted()
      const [saved, drafts] = await Promise.all([readPageCreation(opened, parent.key), listCreateDrafts(opened, parent)])
      signal.throwIfAborted()
      setCandidates(drafts)
      if (saved) {
        setMetadata(metadataFrom(saved))
        setPending(saved)
      }
      setStore(opened)
    }).catch(() => {
      if (!signal.aborted) setError('この端末の作成要求や下書きを読み込めません。')
    })
    return () => controller.abort()
  }, [owner, parent, attempt])

  async function run(operation: (opened: DraftStore, signal: AbortSignal) => Promise<void>) {
    const signal = lifetime.current!.signal
    if (!store || inFlight.current || signal.aborted) return
    inFlight.current = true
    setBusy(true)
    setError('')
    try {
      await operation(store, signal)
    } catch (cause) {
      if (!signal.aborted) setError(cause instanceof EditorInputError ? cause.message : libraryProblem(cause))
    } finally {
      inFlight.current = false
      if (!signal.aborted) setBusy(false)
    }
  }

  function submit(creation: PageCreation) {
    void run(async (opened, signal) => {
      setPending(creation)
      try {
        const receipt = await submitPageCreation(opened, creation, signal)
        signal.throwIfAborted()
        onCreated(receipt, creation.command.payload.request_id, () => forgetPageCreation(opened, parent.key))
      } catch (cause) {
        if (signal.aborted) return
        if (definiteRejection(cause)) {
          try {
            await forgetPageCreation(opened, parent.key)
            signal.throwIfAborted()
            setPending(null)
          } catch {
            signal.throwIfAborted()
            setError('作成要求をこの端末から取り除けません。再試行してください。')
            return
          }
          setError(cause instanceof EditorInputError ? cause.message : libraryProblem(cause))
        } else {
          setError(cause instanceof PageCreationStorageError ? cause.message
            : '作成結果を確認できません。同じ要求で再試行できます。')
        }
      }
    })
  }

  return <WindowWidget title="新規Pageの作成" mode="modal" className="reader-document-creation"
    onClose={cancel} closeDisabled={busy}>
    <DocumentCreationForm value={metadata} change={setMetadata} destination={parent.title}
      disabled={busy || !!pending} closeDisabled={busy} submitDisabled={!store} onOpenLink={onOpenLink}
      create={value => submit(preparePageCreation(parent.key, value))} cancel={cancel} />
    {busy && <p role="status">処理中…</p>}
    {error && <p role="alert">{error}</p>}
    {!store && error && <button type="button" onClick={() => { setError(''); setAttempt(value => value + 1) }}>再試行</button>}
    {!!pending && <>
      {!busy && !error && <p role="status">{pending.receipt ? 'Pageを作成しました。'
        : '作成結果を確認できません。同じ要求で再試行できます。'}</p>}
      <button type="button" disabled={busy} onClick={() => submit(pending)}>{pending.receipt ? '編集を開く' : '再試行'}</button>
    </>}
    {candidates.length > 0 && <details>
      <summary>この端末の別の下書き（{candidates.length}）</summary>
      <ul>{candidates.map(({ candidateId, updatedAt }) => <li key={candidateId}>
        <time dateTime={new Date(updatedAt).toISOString()}>{new Date(updatedAt).toLocaleString('ja-JP')}</time>
        <button type="button" disabled={busy} onClick={() => void run(async (opened, signal) => {
          const target = await reopenCreateDraft(opened, parent, candidateId, signal)
          onRestore(target)
        })}>この下書きを開く</button>
      </li>)}</ul>
    </details>}
  </WindowWidget>
}
