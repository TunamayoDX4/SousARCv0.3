import { useLayoutEffect, useRef, useState, type RefObject } from 'react'
import { creationDescriptions } from '../descriptions.ts'
import { ReaderHttpError } from '../reader/api.ts'
import { DocumentCreationForm, emptyMetadata, type DocumentMetadata } from '../reader/DocumentCreationForm.tsx'
import { libraryProblem } from '../reader/LibraryDialog.tsx'
import { libraryCommand, type LibraryCommand, type LibraryResult } from '../reader/libraryApi.ts'
import type { Entry, Tree } from '../reader/types.ts'
import type { OpenLinkedEntry } from '../reader/useDocumentLinkNavigation.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'

type CreateTagCommand = Extract<LibraryCommand, { action: 'create_tag' }>

export function EditorTagCreation({ tree, book, disabled, close, onCreated, onOpenLink, returnFocusRef }: {
  tree: Tree
  book?: Entry
  disabled: boolean
  close: () => void
  onCreated: (tag: Entry) => void
  onOpenLink?: OpenLinkedEntry
  returnFocusRef: RefObject<HTMLElement | null>
}) {
  const [metadata, setMetadata] = useState(emptyMetadata)
  const [scope, setScope] = useState<'workshop' | 'book'>(book ? 'book' : 'workshop')
  const [busy, setBusy] = useState(false)
  const [retry, setRetry] = useState(false)
  const [error, setError] = useState('')
  const inFlight = useRef(false)
  const pending = useRef<{ command: CreateTagCommand; receipt?: LibraryResult } | null>(null)
  const lifetime = useRef<AbortController | null>(null)
  useLayoutEffect(() => {
    const controller = new AbortController()
    lifetime.current = controller
    return () => controller.abort()
  }, [])
  function cancel() { if (!inFlight.current) close() }

  async function write(command: CreateTagCommand) {
    const signal = lifetime.current!.signal
    if (disabled || inFlight.current || signal.aborted) return
    inFlight.current = true
    const job = pending.current ?? { command }
    pending.current = job
    setBusy(true)
    setRetry(false)
    setError('')
    try {
      // Retain both request identity and any successful receipt across retries.
      job.receipt ??= await libraryCommand(job.command, signal)
      if (signal.aborted) return
      const tag = job.receipt.entry
      if (!tag || tag.kind !== 'tag') throw new Error('Missing created tag')
      onCreated(tag)
      pending.current = null
      close()
    } catch (cause) {
      if (signal.aborted) return
      if (job.receipt) {
        setError('タグは作成済みです。文書への割り当てを再試行してください。')
        setRetry(true)
      } else if (!(cause instanceof ReaderHttpError) || cause.status >= 500 || [408, 429].includes(cause.status)) {
        setError('作成結果を確認できません。同じ要求で再試行できます。')
        setRetry(true)
      } else {
        pending.current = null
        setError(libraryProblem(cause))
      }
    } finally {
      inFlight.current = false
      if (!signal.aborted) setBusy(false)
    }
  }
  function create(value: DocumentMetadata) {
    if (pending.current) return
    void write({ action: 'create_tag', request_id: crypto.randomUUID(), workshop_key: tree.workshop.key,
      book_key: scope === 'book' ? book?.key ?? null : null,
      title: value.title, id: value.id || null, ...creationDescriptions(value) })
  }
  const locked = disabled || busy || retry
  return <WindowWidget title="新規タグの作成" mode="modal" className="reader-document-creation editor-tag-creation"
    onClose={cancel} closeDisabled={busy} returnFocusRef={returnFocusRef}>
    <div onKeyDown={event => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
        event.preventDefault(); event.stopPropagation()
      }
    }}>
      <p>タグ自体は作成時にすぐ保存されます。この文書への割り当ては、文書の「保存」で反映されます。</p>
      <label className="editor-tag-creation__scope">タグの有効範囲<select value={scope} disabled={locked}
        onChange={event => setScope(event.target.value as 'workshop' | 'book')}>
        <option value="workshop">WorkShop Local — {tree.workshop.title}</option>
        {book && <option value="book">Book Local — {book.title}</option>}
      </select></label>
      <DocumentCreationForm value={metadata} change={setMetadata} create={create} cancel={cancel}
        disabled={locked} closeDisabled={busy} onOpenLink={onOpenLink}
        destination={[tree.workshop.title, scope === 'book' ? book?.title : undefined].filter(Boolean).join(' / ')} />
      {busy && <p role="status">タグを作成中…</p>}
      {error && <p role="alert">{error}</p>}
      {retry && <button type="button" disabled={busy || disabled} onClick={() => {
        if (pending.current) void write(pending.current.command)
      }}>同じ要求で再試行</button>}
    </div>
  </WindowWidget>
}
