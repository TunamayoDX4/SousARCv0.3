import type { OpenInspection } from '../references/inspection.ts'
import { invalidExports, rowLabel, targetIndex, targetLabels, type TargetIndex } from './referenceTargets.ts'
import type { DocumentExport } from '../references/types.ts'
import type { AnchorRequest } from '../reader/tabs.ts'
import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react'
import { emptyDescriptions } from '../descriptions.ts'
import { readerRoutes } from '../reader/api'
import { DocumentContent } from '../reader/DocumentContent'
import { copyDocumentLink } from '../reader/linkService.ts'
import { DocumentOverview, useOverview } from '../reader/Overview.tsx'
import { ResourceStatus } from '../reader/ResourceStatus.tsx'
import type { DocumentHeader, EditorTarget, Entry, SaveReceipt, Tree } from '../reader/types'
import { useDocumentLinkNavigation, type OpenLinkedEntry } from '../reader/useDocumentLinkNavigation.ts'
import { readResource, useResource } from '../reader/useResource'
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

function DocumentInformation({ entry, header, creating, id, idLocked, onId, onRetry }: {
  entry: Entry; header?: DocumentHeader; creating: boolean; id: string; idLocked: boolean
  onId: (id: string) => void; onRetry?: () => void
}) {
  const path = header?.breadcrumbs.map(crumb => crumb.segment).join('/')
  return <section className="editor-information" aria-label="文書情報">
    <div className="editor-information-fields">
      {creating ? <>
        <label>文書ID<input type="text" value={id} disabled={idLocked} onChange={event => onId(event.target.value)}
          placeholder="省略時は自動発行" spellCheck={false} autoComplete="off" /></label>
        <div><span>作成先</span><output>{path ?? entry.title}</output></div>
      </> : <>
        <div><span>文書ID</span><output>{id || '未設定'}</output></div>
        <div><span>階層</span><output>{path ?? '—'}</output></div>
      </>}
      {onRetry && <button type="button" onClick={onRetry}>文書情報を再読み込み</button>}
    </div>
  </section>
}

function exportDescription(item: DocumentExport | undefined, index?: TargetIndex) {
  if (!item) return '解除'
  const { name, target } = item
  const label = `「${name}」 · ${targetLabels[target.kind]} · `
  if (target.kind === 'result') return label + `${target.region} の出力 ${target.output}`
  if (target.kind === 'range') return label + `${target.parent} 内の ${target.start.key}（${target.start.offset}）から ${target.end.key}（${target.end.offset}）まで`
  if ('table' in target) {
    const row = index?.rows.get(target.table)
    const place = row ? rowLabel(row) : target.table
    if (target.kind === 'cell') return label + `${place} のセル ${target.key}`
    if (target.kind === 'row') return label + `${place} の ${target.keys.length} 行（先頭 ${target.keys[0]}）`
    return label + `${place} の ${target.height} 行 × ${target.width} 列（左上 ${target.owners[0].key}）`
  }
  const row = index?.rows.get(target.kind === 'blocks' ? target.keys[0] : target.key)
  const range = target.kind === 'blocks'
    ? `${row ? rowLabel(row) + ' から ' : ''}${target.keys.length}件（親 ${target.parent}、${target.keys.join('、')}）`
    : row ? rowLabel(row) : target.key
  return label + range
}

export interface EditorProps {
  owner: string
  target: EditorTarget
  tree?: Tree
  onTagCreated: (tag: Entry) => void
  onSaved: (receipt: SaveReceipt) => void
  onExit: () => void
  active?: boolean
  anchorRequest?: AnchorRequest
  onAnchorHandled?: () => void
  onOpenLink?: OpenLinkedEntry
  onInspectionOpen?: OpenInspection
}

export function DocumentEditor({ owner, target, active = true, anchorRequest, onAnchorHandled,
  tree, onTagCreated, onSaved, onExit, onOpenLink, onInspectionOpen }: EditorProps) {
  const session = useMemo(() => getEditorSession(owner, target), [owner, target])
  const state = useSyncExternalStore(session.subscribe, session.getSnapshot)
  const { draft, conflict, exportConflicts } = state
  const info = useResource('documentHeader', draft ? readerRoutes.documentHeader(draft.entry.key) : null)
  const header = info.result.phase === 'ready' && info.result.value.entry.key === draft?.entry.key ? info.result.value : undefined
  const historyId = JSON.stringify([owner, target.sessionId, state.generation])
  const descriptions = useDescriptionFields(draft ?? emptyDescriptions, draft ? historyId : undefined)
  const link = useDocumentLinkNavigation(onOpenLink)
  const composing = useRef(false)
  const [confirmDiscard, setConfirmDiscard] = useState(false)
  const [showLatest, setShowLatest] = useState(false)
  const latestOverview = useOverview(showLatest ? conflict?.overview_markdown ?? '' : '')
  const draftTargets = useMemo(() => exportConflicts.length && draft?.body ? targetIndex(draft.body) : undefined,
    [exportConflicts.length, draft?.body])
  const latestTargets = useMemo(() => conflict?.body?.metadata?.exports?.length ? targetIndex(conflict.body) : undefined,
    [conflict?.body])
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
  async function copyHeading(anchor: string, signal: AbortSignal) {
    const entry = session.savedHeadingEntry(anchor)
    if (!entry) return null
    const info = header?.entry.key === entry.key ? header
      : await readResource('documentHeader', readerRoutes.documentHeader(entry.key), signal)
    signal.throwIfAborted()
    if (info.entry.key !== entry.key) throw new Error('Unexpected document')
    if (session.savedHeadingEntry(anchor)?.key !== entry.key) return null
    return copyDocumentLink(info.breadcrumbs, anchor)
  }
  const descriptionsValid = (!session.descriptionChanged('short_summary') || descriptions.summaryValid)
    && (!session.descriptionChanged('overview_markdown') || descriptions.overviewValid)
  const broken = useMemo(() => draft?.body ? invalidExports(draft.body) : [], [draft?.body])
  const canSave = !!draft && !state.saving && !conflict &&
    (state.pending || (!broken.length && (creating || state.dirty) && !!draft.title.trim() && descriptionsValid))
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
    onCompositionStartCapture={event => { composing.current = event.currentTarget.contains(event.target as Node) }}
    onCompositionEndCapture={() => { composing.current = false }}
    onKeyDown={event => {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 's' &&
          !composing.current && !event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229) {
        event.preventDefault()
        if (event.currentTarget.contains(event.target as Node)) void save()
      }
    }}>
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
        <p>「自分の変更を最新版に適用」を選ぶと、変更した項目には下書きの値を使います。本文を変更した場合は、下書きの本文全体を使います。輸出は ID ごとに変更をまとめます。</p>
        {exportConflicts.length > 0 && <>
          <p>同じ輸出に異なる変更があります。適用する内容を輸出ごとに選んでください。</p>
          {exportConflicts.map(item => <fieldset key={item.id} className="editor-export-conflict" disabled={state.saving}>
            <legend>輸出 ID {item.id}</legend>
            <label><input type="radio" name={historyId + item.id} checked={item.choice === 'draft'}
              onChange={() => session.chooseExport(item.id, 'draft')} />下書き　{exportDescription(item.draft, draftTargets)}</label>
            <label><input type="radio" name={historyId + item.id} checked={item.choice === 'latest'}
              onChange={() => session.chooseExport(item.id, 'latest')} />最新版　{exportDescription(item.latest, latestTargets)}</label>
          </fieldset>)}
        </>}
        <button type="button" aria-expanded={showLatest} onClick={() => setShowLatest(!showLatest)}>最新版を確認</button>
        <button type="button" disabled={state.saving || exportConflicts.some(item => !item.choice)}
          onClick={() => { session.rebaseConflict(); setShowLatest(false) }}>自分の変更を最新版に適用</button>
        <button type="button" disabled={state.saving}
          onClick={() => { session.useLatest(); setShowLatest(false) }}>サーバーの最新版を使用</button>
        {showLatest && <section className="editor-compare" aria-label="サーバーの最新版">
          <strong>{conflict.entry.title}</strong>
          <dl className="editor-compare-descriptions">
            {conflict.tags && conflict.entry.kind !== 'tag' && <>
              <dt>タグ</dt><dd>{conflict.tags.map(tag => tag.title).join('、') || 'なし'}</dd>
            </>}
            <dt>一言要約</dt><dd>{conflict.short_summary || 'なし'}</dd>
            <dt>概要</dt><dd>{conflict.overview_markdown
              ? <DocumentOverview overview={latestOverview} onDocumentLink={link.follow} /> : 'なし'}</dd>
            <dt>輸出一覧</dt><dd>{conflict.body?.metadata?.exports?.length
              ? <ul>{conflict.body.metadata.exports.map(item => <li key={item.id}>
                {exportDescription(item, latestTargets)} · {item.id}
              </li>)}</ul> : 'なし'}</dd>
          </dl>
          {conflict.body ? <DocumentContent body={conflict.body} tabId={'compare-' + target.sessionId}
            onDocumentLink={link.follow} /> : <p>本文はありません。</p>}
        </section>}
      </>}
    </div>}
    {state.phase === 'loading' && <p className="editor-empty" role="status">読み込み中…</p>}
    {broken.length > 0 && <div className="editor-message" role="alert">
      輸出「{broken[0].name}」{broken.length > 1 && 'ほか' + (broken.length - 1) + '件'}の範囲が見つかりません。
      「参照」→「輸出一覧」で範囲を再指定するか、輸出を解除してください。
    </div>}
    {draft && <RichTextEditor active={active} key={historyId} sessionId={historyId} initialBody={session.bodyForEditing()}
      linkContext={{ entry: draft.entry, tree }} onDocumentLink={link.follow}
      documentKey={!creating && /^[a-f0-9]{8}-[a-f0-9]{4}-7[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/.test(draft.entry.key)
        ? draft.entry.key : undefined}
      anchorRequest={state.phase === 'ready' ? anchorRequest : undefined} onAnchorHandled={onAnchorHandled}
      savedRevision={state.revision} onInspectionOpen={onInspectionOpen}
      headingLinks={{ canCopy: anchor => !!session.savedHeadingEntry(anchor), copy: copyHeading }}
      title={draft.title} onChange={session.changeBody} onAddBody={session.addBody}>
      <label className="editor-title-field"><span>タイトル</span>
        <input type="text" aria-label="文書タイトル" value={draft.title}
          onChange={event => session.changeTitle(event.target.value)} />
      </label>
      {draft.entry.kind !== 'tag' && <EditorTagField entry={draft.entry}
        tags={draft.tags ?? []} tree={tree} disabled={creating || !!conflict || state.phase !== 'ready'}
        onChange={session.changeTag} onCreated={tag => {
          session.changeTag(tag, true)
          onTagCreated(tag)
        }} onOpenLink={onOpenLink} />}
      <DescriptionFields value={draft} analysis={descriptions}
        onSummary={session.changeShortSummary} onOverview={session.changeOverview} onDocumentLink={link.follow} />
      <DocumentInformation entry={draft.entry} header={header} creating={creating} id={draft.id}
        idLocked={state.saving || state.pending} onId={session.changeId}
        onRetry={info.result.phase === 'error' ? info.retry : undefined} />
    </RichTextEditor>}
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
