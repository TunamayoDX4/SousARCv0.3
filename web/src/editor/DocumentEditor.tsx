import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { emptyDescriptions } from '../descriptions.ts'
import { readerRoutes } from '../reader/api'
import { DocumentContent } from '../reader/DocumentContent'
import { DocumentOverview, useOverview } from '../reader/Overview.tsx'
import { ResourceStatus } from '../reader/ResourceStatus.tsx'
import type { EditorTarget, Entry, SaveReceipt, Tree } from '../reader/types'
import { useDocumentLinkNavigation, type OpenLinkedEntry } from '../reader/useDocumentLinkNavigation.ts'
import { useResource } from '../reader/useResource'
import { DescriptionFields, useDescriptionFields } from './DescriptionFields.tsx'
import { EditorTagField } from './EditorTagField'
import { forgetEditorSession, RichTextEditor } from './RichTextEditor'
import { getEditorSession } from './session'
import { onEditorTabClosed } from './tabLifetime.ts'
import './editor.css'

const histories = new Map<string, Map<string, string>>()

onEditorTabClosed((owner, sessionId) => {
  const owned = histories.get(owner)
  const historyId = owned?.get(sessionId)
  if (!owned || !historyId) return
  forgetEditorSession(historyId)
  owned.delete(sessionId)
  if (!owned.size) histories.delete(owner)
})

if (typeof window !== 'undefined') {
  window.addEventListener('sousarc-drafts-cleared', event => {
    const owner = (event as CustomEvent<string>).detail
    for (const id of histories.get(owner)?.values() ?? []) forgetEditorSession(id)
    histories.delete(owner)
  })
}

function DocumentInformation({ entry, creating, id, idLocked, onId, children }: {
  entry: Entry; creating: boolean; id: string; idLocked: boolean; onId: (id: string) => void; children: ReactNode
}) {
  const info = useResource('documentHeader', readerRoutes.documentHeader(entry.key))
  const header = info.result.phase === 'ready' ? info.result.value : null
  const path = header?.breadcrumbs.map(crumb => crumb.segment).join('/')
  return <details className="editor-information">
    <summary>文書情報</summary>
    <div className="editor-information-fields">
      {creating ? <>
        <label>文書ID<input type="text" value={id} disabled={idLocked} onChange={event => onId(event.target.value)}
          placeholder="省略時は自動発行" spellCheck={false} autoComplete="off" /></label>
        <div><span>作成先</span><output>{path ?? entry.title}</output></div>
      </> : <>
        <div><span>文書ID</span><output>{id || '未設定'}</output></div>
        <div><span>階層</span><output>{path ?? '—'}</output></div>
      </>}
      {info.result.phase === 'error' && <button type="button" onClick={info.retry}>文書情報を再読み込み</button>}
    </div>
    {children}
  </details>
}

export interface EditorProps {
  owner: string
  target: EditorTarget
  tree?: Tree
  onTagCreated: (tag: Entry) => void
  onSaved: (receipt: SaveReceipt) => void
  onExit: () => void
  onOpenLink?: OpenLinkedEntry
}

export function DocumentEditor({ owner, target, tree, onTagCreated, onSaved, onExit, onOpenLink }: EditorProps) {
  const session = useMemo(() => getEditorSession(owner, target), [owner, target])
  const state = useSyncExternalStore(session.subscribe, session.getSnapshot)
  const { draft, conflict } = state
  const historyId = JSON.stringify([owner, target.sessionId, state.generation])
  const descriptions = useDescriptionFields(draft ?? emptyDescriptions, draft ? historyId : undefined)
  const link = useDocumentLinkNavigation(onOpenLink)
  const composing = useRef(false)
  const [confirmDiscard, setConfirmDiscard] = useState(false)
  const [showLatest, setShowLatest] = useState(false)
  const latestOverview = useOverview(showLatest ? conflict?.overview_markdown ?? '' : '')
  const notified = useRef('')
  const saveCallback = useRef(onSaved)
  useEffect(() => { saveCallback.current = onSaved }, [onSaved])

  useEffect(() => { void session.open() }, [session])
  useLayoutEffect(() => {
    if (!session.getSnapshot().draft) return
    const sessions = histories.get(owner) ?? new Map<string, string>()
    const old = sessions.get(target.sessionId)
    if (old && old !== historyId) forgetEditorSession(old)
    sessions.set(target.sessionId, historyId)
    histories.set(owner, sessions)
  }, [historyId, owner, session, state.phase, target.sessionId])

  function notify(receipt: SaveReceipt) {
    const identity = receipt.entry.key + '/' + receipt.revision
    if (notified.current === identity) return
    notified.current = identity
    saveCallback.current(receipt)
  }
  useEffect(() => {
    if (state.recoveredReceipt && target.mode === 'create') notify(state.recoveredReceipt)
  }, [state.recoveredReceipt, target.mode])

  const creating = (draft?.mode ?? target.mode) === 'create'
  const descriptionsValid = (!session.descriptionChanged('short_summary') || descriptions.summaryValid)
    && (!session.descriptionChanged('overview_markdown') || descriptions.overviewValid)
  const canSave = !!draft && !state.saving && !conflict &&
    (state.pending || ((creating || state.dirty) && !!draft.title.trim() && descriptionsValid))
  async function save() {
    if (!canSave || composing.current) return
    const receipt = await session.save()
    if (receipt) notify(receipt)
  }

  let status = creating ? '未作成' : state.revision === null ? '' : `作業版 ${state.revision}`
  if (state.saving) status = 'サーバーに保存中…'
  else if (state.pending) status = '保存結果を確認してください'
  else if (state.dirty) status = 'サーバーに未保存'
  else if (state.revision === '0') status = '原本'
  const localStatus = state.local === 'unavailable' ? 'この端末に下書きを保存できません。' :
    state.dirty && state.local === 'saved' ? '端末に下書き保存済み' :
      state.dirty && state.local === 'writing' ? '端末に下書きを保存中…' : ''

  return <section className="document-editor" role="form" aria-label={creating ? '子ページ作成' : '文書の編集'}
    onCompositionStartCapture={() => { composing.current = true }}
    onCompositionEndCapture={() => { composing.current = false }}
    onKeyDown={event => {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 's' &&
          !composing.current && !event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229) {
        event.preventDefault()
        void save()
      }
    }}>
    <header className="editor-header">
      <span className="editor-mode-label">{creating ? '子ページ作成' : '文書の編集'}</span>
      <label className="editor-title-field"><span>タイトル</span>
        <input type="text" aria-label="文書タイトル" value={draft?.title ?? ''} disabled={!draft}
          onChange={event => session.changeTitle(event.target.value)} />
      </label>
    </header>
    {draft && draft.entry.kind !== 'tag' && <EditorTagField key={draft.entry.key} entry={draft.entry}
      tags={draft.tags ?? []} tree={tree} disabled={creating || !!conflict || state.phase !== 'ready'}
      onChange={session.changeTag} onCreated={tag => {
        session.changeTag(tag, true)
        onTagCreated(tag)
      }} onOpenLink={onOpenLink} />}
    {draft && <DocumentInformation key={draft.entry.key} entry={draft.entry}
      creating={creating} id={draft.id} idLocked={state.saving || state.pending} onId={session.changeId}>
      <DescriptionFields key={historyId} value={draft} analysis={descriptions}
        onSummary={session.changeShortSummary} onOverview={session.changeOverview} onDocumentLink={link.follow} />
    </DocumentInformation>}
    {link.phase !== 'idle' && <div className="editor-message">
      <ResourceStatus name="リンク先の文書" phase={link.phase} retry={link.retry} />
    </div>}
    {state.candidates.length > 0 && <details className="editor-other-drafts">
      <summary>この端末の別の下書き（{state.candidates.length}）</summary>
      <ul>{state.candidates.map(candidate => <li key={candidate.candidateId}>
        <time dateTime={new Date(candidate.updatedAt).toISOString()}>{new Date(candidate.updatedAt).toLocaleString('ja-JP')}</time>
        <button type="button" disabled={state.saving || state.dirty || state.pending}
          onClick={() => void session.restoreCandidate(candidate.candidateId)}>この下書きを開く</button>
      </li>)}</ul>
    </details>}
    {(state.problem || conflict) && <div className="editor-message">
      {state.problem && <p role="alert">{state.problem}</p>}
      {state.phase === 'error' && <button type="button" onClick={() => void session.open()}>再試行</button>}
      {conflict && <>
        <p>サーバーに新しい版があります（作業版 {conflict.revision}）。</p>
        <p>「自分の変更を最新版に適用」を選ぶと、変更した項目には下書きの値を使います。本文を変更した場合は、下書きの本文全体を使います。</p>
        <button type="button" aria-expanded={showLatest} onClick={() => setShowLatest(!showLatest)}>最新版を確認</button>
        <button type="button" onClick={() => { session.rebaseConflict(); setShowLatest(false) }}>自分の変更を最新版に適用</button>
        <button type="button" onClick={() => { session.useLatest(); setShowLatest(false) }}>サーバーの最新版を使用</button>
        {showLatest && <section className="editor-compare" aria-label="サーバーの最新版">
          <strong>{conflict.entry.title}</strong>
          <dl className="editor-compare-descriptions">
            {conflict.tags && conflict.entry.kind !== 'tag' && <>
              <dt>タグ</dt><dd>{conflict.tags.map(tag => tag.title).join('、') || 'なし'}</dd>
            </>}
            <dt>一言要約</dt><dd>{conflict.short_summary || 'なし'}</dd>
            <dt>概要</dt><dd>{conflict.overview_markdown
              ? <DocumentOverview overview={latestOverview} onDocumentLink={link.follow} /> : 'なし'}</dd>
          </dl>
          {conflict.body ? <DocumentContent body={conflict.body} tabId={'compare-' + target.sessionId}
            onDocumentLink={link.follow} /> : <p>本文はありません。</p>}
        </section>}
      </>}
    </div>}
    {state.phase === 'loading' && <p className="editor-empty" role="status">読み込み中…</p>}
    {draft && (draft.body
      ? <RichTextEditor key={historyId} sessionId={historyId} initialBody={draft.body}
          onChange={body => session.changeBody(body)} />
      : <div className="editor-empty"><p>本文はありません。</p>
          <button type="button" onClick={() => session.addBody()}>本文を追加</button></div>)}
    <footer className="editor-actions">
      <div className="editor-save-status" role="status"><span>{status}</span>{localStatus && <span>{localStatus}</span>}</div>
      <div className="editor-action-buttons">
        {confirmDiscard ? <>
          <span>端末の下書きを破棄しますか？</span>
          <button type="button" onClick={() => { void session.discard().then(() => setConfirmDiscard(false)) }}>破棄する</button>
          <button type="button" onClick={() => setConfirmDiscard(false)}>やめる</button>
        </> : <>
          {(state.dirty || state.pending) && <button type="button" disabled={state.saving || state.pending}
            onClick={() => setConfirmDiscard(true)}>下書きを破棄</button>}
          <button type="button" onClick={onExit}>{creating ? 'キャンセル' : '閲覧に戻る'}</button>
          <button type="button" className="editor-save" disabled={!canSave}
            onClick={() => void save()}>{state.pending && !state.saving ? '保存を再試行' : '保存'}</button>
        </>}
      </div>
    </footer>
  </section>
}
