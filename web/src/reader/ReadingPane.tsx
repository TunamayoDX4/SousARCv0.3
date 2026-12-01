import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react'
import { readerRoutes } from './api.ts'
import { DocumentContent } from './DocumentContent'
import { ResourceStatus } from './ResourceStatus'
import { updateTab, type ReaderTab, type Search, type Tabs } from './tabs.ts'
import type { Entry, Hit, Workshop } from './types.ts'
import { useResource } from './useResource'

type OpenEntry = (entry: Entry, anchor?: string | null) => void

export function capturePosition(state: Tabs, pane: HTMLElement | null): Tabs {
  if (!pane?.clientHeight || pane.dataset.positionReady !== 'true' || pane.dataset.tab !== String(state.active)) return state
  const tab = state.tabs.find(item => item.id === state.active)!
  const field = tab.showingSearch ? 'searchTop' : 'position'
  if (pane.dataset.scrollField !== field) return state
  if (!tab.showingSearch && typeof tab.selection === 'object' && tab.selection?.key !== pane.dataset.entryKey) return state
  const top = Math.max(0, pane.scrollTop)
  return tab[field] === top ? state : updateTab(state, tab.id, { [field]: top })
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
  paneRef: RefObject<HTMLElement | null>
  tab: ReaderTab
  entry: Entry | null
  workshops: Workshop[]
  visible: boolean
  navOpen: boolean
  openNav: () => void
  metadataPhase: 'idle' | 'loading' | 'ready' | 'error' | 'missing'
  retryMetadata: () => void
  onOpen: OpenEntry
  onReturn: () => void
  onMissing: (source: ReaderTab) => void
}

export function ReadingPane({ paneRef, tab, entry, workshops, visible, navOpen, openNav,
  metadataPhase, retryMetadata, onOpen, onReturn, onMissing }: PaneProps) {
  const search = tab.showingSearch ? tab.search : null
  const document = useResource('document', entry && !search ? readerRoutes.document(entry.key) : null)
  const related = useResource('entries', entry?.kind === 'tag' && !search ? readerRoutes.entries(entry.key) : null)
  const hits = useResource('hits', search ? readerRoutes.hits(search.query, search.workshop) : null)
  const ready = search ? hits.result.phase === 'ready'
    : document.result.phase === 'ready' && related.result.phase !== 'loading'
  const position = useRef(search ? tab.searchTop : tab.position)
  const positioned = useRef(false)
  useLayoutEffect(() => {
    const pane = paneRef.current
    if (!pane || !ready || !visible || positioned.current) return
    if (typeof position.current === 'number') pane.scrollTop = position.current
    else pane.querySelector(`[data-anchor="${CSS.escape(position.current)}"]`)?.scrollIntoView({ block: 'start', inline: 'nearest' })
    positioned.current = true
    pane.dataset.positionReady = 'true'
  }, [ready, visible, paneRef])

  const missing = document.result.phase === 'missing' || related.result.phase === 'missing' || hits.result.phase === 'missing'
  useEffect(() => {
    if (missing) onMissing(tab)
  }, [missing, onMissing, tab])

  return (
    <main className="reader-main" ref={paneRef} data-tab={tab.id} data-entry-key={entry?.key}
      data-scroll-field={search ? 'searchTop' : 'position'}>
      <div id="reader-panel" role="tabpanel" aria-labelledby={`reader-tab-${tab.id}`} tabIndex={0}>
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
            <article aria-label={entry.title} aria-busy={document.result.phase === 'loading'}>
              {document.result.phase === 'ready' && document.result.value
                ? <DocumentContent body={document.result.value} />
                : <div className="reader-results">
                  <h1>{entry.title}</h1>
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
    </main>
  )
}
