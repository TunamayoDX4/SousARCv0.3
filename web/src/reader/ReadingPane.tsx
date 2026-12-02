import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { readerRoutes } from './api.ts'
import { updateReadAddress } from './documentAddress.ts'
import { DocumentContent } from './DocumentContent'
import { DocumentViewHeader } from './DocumentViewHeader'
import { DocumentOverview, useOverview } from './Overview.tsx'
import { menuHandlers } from './ReaderMenus'
import type { MenuAnchor } from './contextMenuTypes.ts'
import { ResourceStatus } from './ResourceStatus'
import { updateTab, type ReaderTab, type Search, type Tabs } from './tabs.ts'
import type { DocumentHeader, Entry, Hit, Workshop } from './types.ts'
import { useDocumentLinkNavigation } from './useDocumentLinkNavigation.ts'
import { useResource } from './useResource'

type OpenEntry = (entry: Entry, anchor?: string | null) => void

type ViewPosition = { id: number; entry?: string; search?: string; top: number }

export function readPositions(reader: HTMLElement | null): ViewPosition[] {
  const positions: ViewPosition[] = []
  for (const pane of reader?.querySelectorAll<HTMLElement>('.reader-main[data-position-ready="true"]') ?? []) {
    // 狭幅で隠した要素はscrollTopが0を返すため、直前の表示位置を使う。
    const top = pane.clientHeight ? pane.scrollTop : Number(pane.dataset.readTop)
    if (Number.isFinite(top)) positions.push({
      id: Number(pane.dataset.tab), entry: pane.dataset.entryKey, search: pane.dataset.search, top: Math.max(0, top),
    })
  }
  return positions
}

export function withPositions(state: Tabs, positions: ViewPosition[]): Tabs {
  for (const { id, entry, search, top } of positions) {
    const tab = state.tabs.find(item => item.id === id)
    if (!tab || tab.showingSearch !== (search !== undefined)) continue
    if (tab.showingSearch ? JSON.stringify(tab.search) !== search
      : !tab.selection || (tab.selection !== 'first' && tab.selection.key !== entry)) continue
    const field = tab.showingSearch ? 'searchTop' : 'position'
    if (tab[field] !== top) state = updateTab(state, id, { [field]: top })
  }
  return state
}

function LinkList({ entries, onOpen }: { entries: Entry[]; onOpen: OpenEntry }) {
  return <ul className="reader-links">{entries.map(entry => (
    <li key={entry.key}>
      <button type="button" className="reader-link" onClick={() => onOpen(entry)}>
        <strong>{entry.title}</strong>
        {entry.id && <small>{entry.id}</small>}
      </button>
    </li>
  ))}</ul>
}

function HitList({ hits, search, workshops, onOpen }: {
  hits: Hit[]; search: Search; workshops: Workshop[]; onOpen: OpenEntry
}) {
  const names = new Map(workshops.map(workshop => [workshop.key, workshop.title]))
  return hits.length ? (
    <ul className="reader-links">
      {hits.map(({ entry, field, anchor, snippet }, index) => (
        <li key={`${entry.key}:${field}:${anchor ?? ''}:${index}`}>
          <button type="button" className="reader-link" onClick={() => onOpen(entry, anchor)}>
            <strong>{entry.title}</strong>
            {entry.workshop && search.workshop === null && <small>{names.get(entry.workshop)}</small>}
            {snippet !== entry.title && <span>{snippet}</span>}
          </button>
        </li>
      ))}
    </ul>
  ) : <p role="status">一致する文書はありません。</p>
}

type PaneProps = {
  panelId: string
  tab: ReaderTab
  entry: Entry | null
  workshops: Workshop[]
  refresh: number
  orderRefresh: number
  syncAddress: boolean
  visible: boolean
  navOpen: boolean
  openNav: () => void
  metadataPhase: 'idle' | 'loading' | 'ready' | 'error' | 'missing'
  retryMetadata: () => void
  onOpen: OpenEntry
  onDocumentMenu: (anchor: MenuAnchor, entry: Entry, header?: DocumentHeader) => void
  onCreateChild: (tab: ReaderTab, entry: Entry, trigger: HTMLButtonElement) => void
  onUpdate: (tab: ReaderTab, entry: Entry) => void
  onReturn: () => void
  onMissing: (source: ReaderTab) => void
}

export function ReadingPane({ panelId, tab, entry, workshops, refresh, orderRefresh, syncAddress, visible, navOpen, openNav,
  metadataPhase, retryMetadata, onOpen, onDocumentMenu, onCreateChild, onUpdate, onReturn, onMissing }: PaneProps) {
  const paneRef = useRef<HTMLDivElement>(null)
  const [opened, setOpened] = useState(visible)
  if (visible && !opened) setOpened(true)
  const load = visible || opened
  const search = tab.showingSearch ? tab.search : null
  const header = useResource('documentHeader', load && entry && !search ? readerRoutes.documentHeader(entry.key) : null, refresh, orderRefresh)
  const document = useResource('document', load && entry && !search ? readerRoutes.document(entry.key) : null, refresh)
  const related = useResource('entries', load && entry?.kind === 'tag' && !search ? readerRoutes.entries(entry.key) : null, refresh, orderRefresh)
  const hits = useResource('hits', load && search ? readerRoutes.hits(search.query, search.workshop) : null, refresh, orderRefresh)
  const info = header.result.phase === 'ready' ? header.result.value : null
  const overview = useOverview(info?.overview_markdown ?? '')
  const showOverview = overview.phase === 'ready' ? overview.value.html || info?.summary : true
  useEffect(() => {
    if (syncAddress && header.result.phase === 'ready') {
      updateReadAddress(header.result.value.breadcrumbs.map(crumb => crumb.segment).join('/'))
    }
  }, [syncAddress, header.result])
  const link = useDocumentLinkNavigation(onOpen)
  const ready = search ? hits.result.phase === 'ready'
    : document.result.phase === 'ready' && related.result.phase !== 'loading' && header.result.phase !== 'loading'
      && overview.phase !== 'loading'
  const position = useRef(search ? tab.searchTop : tab.position)
  const positioned = useRef(false)
  useLayoutEffect(() => {
    const pane = paneRef.current
    if (!pane || !ready || !visible || positioned.current) return
    if (typeof position.current === 'number') pane.scrollTop = position.current
    else pane.querySelector(`[data-anchor="${CSS.escape(position.current)}"]`)?.scrollIntoView({ block: 'start', inline: 'nearest' })
    positioned.current = true
    pane.dataset.readTop = String(pane.scrollTop)
    pane.dataset.positionReady = 'true'
  }, [ready, visible, paneRef])

  const missing = document.result.phase === 'missing' || related.result.phase === 'missing' || hits.result.phase === 'missing'
  useEffect(() => {
    if (missing) onMissing(tab)
  }, [missing, onMissing, tab])

  return (
    <div id={panelId} className="reader-panel" role="tabpanel" aria-labelledby={`reader-tab-${tab.id}`} tabIndex={-1}
      {...(entry && !search && menuHandlers(anchor => onDocumentMenu(anchor, entry, info ?? undefined)))}>
      {entry && !search && <DocumentViewHeader entry={entry}
        info={info}
        failed={header.result.phase === 'error' || header.result.phase === 'missing'} retry={header.retry} onOpen={onOpen}
        onCreateChild={(target, trigger) => onCreateChild(tab, target, trigger)} onUpdate={target => onUpdate(tab, target)} />}
      {link.phase !== 'idle' && <div className="reader-document-link-status">
        <ResourceStatus name="リンク先の文書" phase={link.phase} retry={link.retry} />
      </div>}
      <div className="reader-main" ref={paneRef} tabIndex={0} data-tab={tab.id} data-entry-key={entry?.key}
        data-search={search ? JSON.stringify(search) : undefined} onScroll={event => {
          const pane = event.currentTarget
          if (pane.clientHeight && positioned.current) pane.dataset.readTop = String(pane.scrollTop)
        }}>
        {tab.search && !search && <div className="reader-return">
          <button type="button" onClick={onReturn}>検索結果へ戻る</button>
        </div>}
        {search ? (
          <section className="reader-results" aria-label="検索結果" aria-busy={hits.result.phase === 'loading'}>
            <h1>検索結果</h1>
            <p className="reader-result-context">{search.workshop === null ? '全WorkShop' :
              workshops.find(item => item.key === search.workshop)?.title} ・ 「{search.query}」</p>
            <ResourceStatus name="検索結果" phase={hits.result.phase} retry={hits.retry} />
            {hits.result.phase === 'ready' && <HitList hits={hits.result.value} search={search} workshops={workshops} onOpen={onOpen} />}
          </section>
        ) : entry ? (
          <>
            {showOverview && <section className="reader-document-overview" aria-label="概要">
              <strong className="reader-document-overview-label" aria-hidden="true">概要</strong>
              <DocumentOverview overview={overview} fallback={info?.summary ?? undefined} onDocumentLink={link.follow} />
            </section>}
            <article aria-label={entry.title} aria-busy={document.result.phase === 'loading'}>
              {document.result.phase === 'ready' && document.result.value
                ? <DocumentContent body={document.result.value} tabId={tab.id} onDocumentLink={link.follow} />
                : <div className="reader-results">
                  <ResourceStatus name="本文" phase={document.result.phase} retry={document.retry} />
                  {document.result.phase === 'ready' && <p>本文はありません。</p>}
                </div>}
            </article>
            {entry.kind === 'tag' && <section className="reader-results" aria-label="関連文書">
              <h2>関連文書</h2>
              <ResourceStatus name="関連文書" phase={related.result.phase} retry={related.retry} />
              {related.result.phase === 'ready' && (related.result.value.length
                ? <LinkList entries={related.result.value} onOpen={onOpen} /> : <p>関連文書はありません。</p>)}
            </section>}
          </>
        ) : tab.selection && metadataPhase !== 'ready' ? (
          <ResourceStatus name="文書一覧" phase={metadataPhase} retry={retryMetadata} />
        ) : (
          <div className="reader-empty">
            <p>左のナビゲーションから文書を選んでください。</p>
            {!navOpen && <button type="button" onClick={openNav}>ナビゲーションを開く</button>}
          </div>
        )}
      </div>
    </div>
  )
}
