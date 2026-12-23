import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { InspectionDialog } from '../references/InspectionDialog.tsx'
import type { OpenInspection } from '../references/inspection.ts'
import { readerRoutes } from './api.ts'
import { defaultCollectionDefinitions } from './collectionConfig.ts'
import { defaultCollectionDisplay, type CollectionDisplay } from './collectionSettings.ts'
import { updateReadAddress } from './documentAddress.ts'
import type { ReferenceNavigation } from './documentLink.ts'
import { DocumentCollection } from './DocumentCollection'
import { DocumentContent } from './DocumentContent'
import { CollectionViewHeader, DocumentViewHeader } from './DocumentViewHeader'
import { DocumentOverview, useOverview } from './Overview.tsx'
import type { MenuRegion } from './ReaderMenus'
import { revealReaderAnchor, revealReaderInspection } from './readerAnchors.ts'
import { ResourceStatus } from './ResourceStatus'
import { updateTab, type AnchorRequest, type CollectionOrigin, type ReaderTab, type Tabs } from './tabs.ts'
import type { Entry, ReorderEntries, Workshop } from './types.ts'
import { useDocumentLinkNavigation } from './useDocumentLinkNavigation.ts'
import { useSearchResults } from './PaneSearch'
import { SearchHits } from './SearchHits'
import { readResource, useResource } from './useResource'
import { readReferenceSource } from '../references/sources.ts'

type OpenEntry = (entry: Entry, anchor?: string | null, bodySearch?: boolean, navigation?: ReferenceNavigation) => void

type ViewPosition = { id: number; entry?: string; search?: string; collection: boolean; top: number }

export function readPositions(reader: HTMLElement | null): ViewPosition[] {
  const positions: ViewPosition[] = []
  for (const pane of reader?.querySelectorAll<HTMLElement>('.reader-main[data-position-ready="true"]') ?? []) {
    // 狭幅で隠した要素はscrollTopが0を返すため、直前の表示位置を使う。
    const top = pane.clientHeight ? pane.scrollTop : Number(pane.dataset.readTop)
    if (Number.isFinite(top)) positions.push({
      id: Number(pane.dataset.tab), entry: pane.dataset.entryKey, search: pane.dataset.search,
      collection: pane.dataset.collection === 'true', top: Math.max(0, top),
    })
  }
  return positions
}

export function withPositions(state: Tabs, positions: ViewPosition[]): Tabs {
  for (const { id, entry, search, collection, top } of positions) {
    const tab = state.tabs.find(item => item.id === id)
    if (!tab || tab.showingSearch !== (search !== undefined)) continue
    if (tab.showingSearch ? JSON.stringify(tab.search) !== search
      : !tab.selection || (tab.selection !== 'first' && tab.selection.key !== entry)) continue
    if (!tab.showingSearch && !!tab.collectionView?.open !== collection) continue
    if (collection && tab.collectionView) {
      if (tab.collectionView.top !== top) state = updateTab(state, id, { collectionView: { ...tab.collectionView, top } })
      continue
    }
    const field = tab.showingSearch ? 'searchTop' : 'position'
    if (tab[field] !== top) state = updateTab(state, id, { [field]: top })
  }
  return state
}

type PaneProps = {
  panelId: string
  tab: ReaderTab
  entry: Entry | null
  bookTitle?: string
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
  onInspectionOpen: OpenInspection
  menuRegion: MenuRegion
  workshop: Workshop | null
  onCreateChild: (tab: ReaderTab, entry: Entry, trigger: HTMLButtonElement) => void
  onUpdate: (tab: ReaderTab, entry: Entry) => void
  onReturn: () => void
  onCollectionView: (origin?: CollectionOrigin) => void
  onCollectionDisplay: (display: CollectionDisplay) => void
  onReorder: (workshop: string, input: ReorderEntries) => Promise<void>
  onMissing: (source: ReaderTab) => void
  onAnchorHandled: (id: number, request: AnchorRequest, position: number) => void
}

export function ReadingPane({ panelId, tab, entry, workshops, bookTitle, refresh, orderRefresh, syncAddress, visible, navOpen, openNav,
  metadataPhase, retryMetadata, onOpen, onInspectionOpen, menuRegion, workshop, onCreateChild, onUpdate, onReturn, onMissing,
  onCollectionView, onCollectionDisplay, onReorder, onAnchorHandled }: PaneProps) {
  const [healthOpen, setHealthOpen] = useState(false)
  const [missingDestination, setMissingDestination] = useState<'inspection' | 'anchor' | null>(null)
  useEffect(() => { if (!visible || entry?.kind !== 'book' || tab.showingSearch || tab.collectionView?.open) setHealthOpen(false) },
    [visible, entry?.kind, tab.showingSearch, tab.collectionView?.open])
  const paneRef = useRef<HTMLDivElement>(null)
  const positioned = useRef<HTMLDivElement>(null)
  const handledAnchor = useRef<AnchorRequest>(null)
  const focusTarget = useRef<CollectionOrigin | 'return'>(null)
  const [opened, setOpened] = useState(visible)
  if (visible && !opened) setOpened(true)
  const load = visible || opened
  const search = tab.showingSearch ? tab.search : null
  const parent = load && !search ? entry : null
  const header = useResource('documentHeader', parent ? readerRoutes.documentHeader(parent.key) : null, refresh, orderRefresh)
  // Link inspection always starts in a new reader tab. Keep its initial
  // loader stable when the one-shot focus request is consumed. The legacy
  // v9/v10 render projection can omit link keys, so request the keyed source.
  const [loadDocument] = useState(() => {
    const key = tab.anchorRequest?.inspection?.kind === 'link' && tab.selection !== 'first' && tab.selection?.key
    if (!key) return readResource
    return async (kind: 'document', path: string, signal: AbortSignal) => {
      const body = await readResource(kind, path, signal)
      return path === readerRoutes.document(key) && body && body.schema_version < 11
        ? readReferenceSource(key, signal) : body
    }
  })
  const document = useResource('document', parent ? readerRoutes.document(parent.key) : null, refresh, 0, loadDocument)
  const display = tab.collectionDisplay ?? defaultCollectionDisplay
  const showingCollection = !!entry && !search && !!tab.collectionView?.open
  const layout = showingCollection ? display.layout : 'list'
  const label = entry?.kind === 'tag' ? '関連文書' : entry?.kind === 'book' ? '子ページ・タグ' : '子ページ'
  const fields = defaultCollectionDefinitions[layout].fields
  const collection = useResource('collection', parent ? readerRoutes.collection(parent.key, fields) : null, refresh + orderRefresh)
  const count = collection.result.phase === 'ready' ? collection.result.value.items.length : undefined
  const hits = useSearchResults(load ? search : null, refresh, orderRefresh)
  const info = header.result.phase === 'ready' ? header.result.value : null
  const overview = useOverview(info?.overview_markdown ?? '')
  const showOverview = overview.phase === 'ready' ? overview.value.html || info?.summary : true
  useEffect(() => {
    if (syncAddress && header.result.phase === 'ready') {
      updateReadAddress(header.result.value.breadcrumbs.map(crumb => crumb.segment).join('/'))
    }
  }, [syncAddress, header.result])
  const link = useDocumentLinkNavigation((target, anchor, navigation) => onOpen(target, anchor, false, navigation))
  const ready = search ? hits.result.phase === 'ready'
    : showingCollection ? collection.result.phase === 'ready' && header.result.phase !== 'loading'
    : document.result.phase === 'ready'
      && collection.result.phase !== 'loading' && header.result.phase !== 'loading' && overview.phase !== 'loading'
  const position = search ? tab.searchTop : showingCollection ? tab.collectionView!.top : tab.position
  const back = tab.referenceReturn
  const anchorRequest = !search && !showingCollection ? tab.anchorRequest : undefined
  // 文頭から開くときは、末尾の一覧を読み込み中でも本文の読み位置を記録する。
  const canPosition = ready || (!!parent && !showingCollection && position === 0)
  const viewKey = showingCollection ? `collection:${layout}:${display.sort}` : 'body'
  useLayoutEffect(() => {
    setMissingDestination(null)
  }, [tab.selection, viewKey])
  useLayoutEffect(() => {
    const pane = paneRef.current
    if (!pane || !visible) return
    const pendingAnchor = anchorRequest !== handledAnchor.current ? anchorRequest : undefined
    let observer: ResizeObserver | undefined
    if (pendingAnchor ? ready : canPosition && positioned.current !== pane) {
      const anchor = pendingAnchor?.anchor ?? (typeof position === 'string' ? position : null)
      const inspection = pendingAnchor?.inspection
      const exact = inspection && anchor !== null ? revealReaderInspection(pane, anchor, inspection) : null
      const destination = exact ?? (anchor === null ? null
        : revealReaderAnchor(pane, anchor, pendingAnchor?.bodySearch, pendingAnchor?.target))
      if (pendingAnchor) {
        if (inspection) setMissingDestination(exact ? null : 'inspection')
        else setMissingDestination(!destination && !pendingAnchor.bodySearch && !pendingAnchor.target ? 'anchor' : null)
        if (exact) {
          exact.setAttribute('tabindex', '-1')
          exact.setAttribute('data-inspection-focus', '')
          exact.focus({ preventScroll: true })
        }
      }
      if (destination) {
        destination.scrollIntoView({ block: 'start', inline: 'nearest' })
      } else if (typeof position === 'number' && positioned.current !== pane) {
        pane.scrollTop = position
        const content = layout !== 'list' && pane.querySelector(':scope > [data-reader-collection]')
        if (content && pane.scrollTop + 1 < position) {
          // カードの概要が後から描画される場合は、内容の高さが足りるまで復元を試みる。
          let last = pane.scrollTop
          const resize = new ResizeObserver(() => {
            if (pane.scrollTop !== last) {
              resize.disconnect()
              return
            }
            pane.scrollTop = position
            last = pane.scrollTop
            if (last + 1 >= position) resize.disconnect()
          })
          resize.observe(content)
          observer = resize
        }
      }
      positioned.current = pane
      pane.dataset.readTop = String(pane.scrollTop)
      pane.dataset.positionReady = 'true'
      if (pendingAnchor) {
        handledAnchor.current = pendingAnchor
        onAnchorHandled(tab.id, pendingAnchor, pane.scrollTop)
      }
    }
    const target = focusTarget.current
    if (target && (target === 'return' ? showingCollection : !showingCollection && (ready || document.result.phase === 'error'))) {
      const focus = pane.parentElement?.querySelector<HTMLElement>(`[data-collection-switch="${target}"]`) ?? pane
      focus.focus({ preventScroll: true })
      focusTarget.current = null
    }
    return () => observer?.disconnect()
  }, [anchorRequest, canPosition, document.result.phase, layout, onAnchorHandled, position, ready, showingCollection, tab.id, viewKey, visible])

  const missing = document.result.phase === 'missing' || hits.result.phase === 'missing'
  useEffect(() => {
    if (missing) onMissing(tab)
  }, [missing, onMissing, tab])

  function switchCollection(origin?: CollectionOrigin) {
    focusTarget.current = origin ? 'return' : tab.collectionView?.origin ?? 'header'
    onCollectionView(origin)
  }
  function showCollectionButton(origin: CollectionOrigin) {
    if (count === undefined) return null
    return <button type="button" data-collection-switch={origin} onClick={() => switchCollection(origin)}>
      {label}を表示（{count}件）
    </button>
  }
  const reorderWorkshop = entry?.kind !== 'tag' && display.sort === 'manual' ? entry?.workshop : null
  const collectionContent = <>
    <ResourceStatus name={label} phase={collection.result.phase} retry={collection.retry} />
    {collection.result.phase === 'ready' && <DocumentCollection collection={collection.result.value}
      layout={layout} sort={display.sort} label={label} onOpen={onOpen} onDocumentLink={link.follow!}
      onReorder={reorderWorkshop ? input => onReorder(reorderWorkshop, input) : undefined} />}
  </>

  return (
    <div id={panelId} className="reader-panel" role="tabpanel" aria-labelledby={`reader-tab-${tab.id}`} tabIndex={-1}
      {...(entry && !search && !showingCollection && menuRegion(element =>
        element.closest('[data-reader-collection], [data-collection-switch]') ? null
          : { area: 'document', entry, header: info ?? undefined, sourceId: tab.id, workshop, book: null }))}>
      {showingCollection && <CollectionViewHeader title={info?.entry.title ?? entry.title}
        summary={info?.short_summary || info?.summary} count={count} display={display} onChange={onCollectionDisplay}
        onReturn={() => switchCollection()} />}
      {entry && !search && !showingCollection && <DocumentViewHeader entry={entry}
        info={info}
        failed={header.result.phase === 'error' || header.result.phase === 'missing'} retry={header.retry} onOpen={onOpen}
        onCreateChild={(target, trigger) => onCreateChild(tab, target, trigger)} onUpdate={target => onUpdate(tab, target)}
        collectionSwitch={showCollectionButton('header')} onHealth={() => setHealthOpen(true)} />}
      {healthOpen && visible && entry?.kind === 'book' && !search && !showingCollection &&
        <InspectionDialog book={entry.key} close={() => setHealthOpen(false)} open={onInspectionOpen} />}
      {missingDestination && <div className="reader-document-link-status" role="status">
        {missingDestination === 'inspection' ? '保存版の問題箇所が見つかりません。参照の一覧を再取得してください。'
          : '移動先の見出しや表が保存版に見つかりません。'}
        <button type="button" onClick={() => setMissingDestination(null)}>閉じる</button>
      </div>}
      {back && !search && !showingCollection && <div className="reader-document-link-status">
        <button type="button" onClick={() => link.follow?.(back.key, back.anchor, { target: 'insertion' })}>参照の挿入位置へ戻る</button>
      </div>}
      {link.phase !== 'idle' && <div className="reader-document-link-status">
        <ResourceStatus name="リンク先の文書" phase={link.phase} retry={link.retry} />
      </div>}
      <div key={viewKey} className="reader-main" ref={paneRef} tabIndex={0} data-tab={tab.id} data-entry-key={entry?.key}
        data-collection={showingCollection || undefined}
        data-search={search ? JSON.stringify(search) : undefined} onScroll={event => {
          const pane = event.currentTarget
          if (pane.clientHeight && positioned.current === pane) pane.dataset.readTop = String(pane.scrollTop)
        }}>
        {tab.search && !search && <div className="reader-return">
          <button type="button" onClick={onReturn}>検索結果へ戻る</button>
        </div>}
        {search ? (
          <section className="reader-results" aria-label="検索結果" aria-busy={hits.pending}>
            <h1>検索結果</h1>
            <p className="reader-result-context">{search.book ? bookTitle ?? 'Book' : search.workshop === null ? '全WorkShop' :
              workshops.find(item => item.key === search.workshop)?.title} ・ 「{search.query}」</p>
            <ResourceStatus name="検索結果" phase={hits.result.phase} retry={hits.retry} />
            {hits.result.phase === 'error' && hits.result.message && <p role="alert">{hits.result.message}</p>}
            {hits.result.phase === 'ready' && <SearchHits {...hits.result.value} across={search.workshop === null && !search.book}
              workshops={workshops} onOpen={onOpen} />}
          </section>
        ) : showingCollection ? (
          <section aria-label={label} data-reader-collection>{collectionContent}</section>
        ) : entry ? (
          <>
            {showOverview && <section className="reader-document-overview" aria-label="概要">
              <strong className="reader-document-overview-label" aria-hidden="true">概要</strong>
              <DocumentOverview overview={overview} fallback={info?.summary ?? undefined} onDocumentLink={link.follow} />
            </section>}
            <article aria-label={entry.title} aria-busy={document.result.phase === 'loading'}>
              {document.result.phase === 'ready' && document.result.value
                ? <DocumentContent body={document.result.value} tabId={tab.id} documentKey={entry.key}
                  refresh={refresh} onDocumentLink={link.follow} />
                : <div className="reader-results">
                  <ResourceStatus name="本文" phase={document.result.phase} retry={document.retry} />
                  {document.result.phase === 'ready' && <p>本文はありません。</p>}
                </div>}
            </article>
            <section className="reader-document-collection" aria-label={label} data-reader-collection>
              <div className="reader-collection-controls">
                <h2>{label}</h2>
                {showCollectionButton('footer')}
              </div>
              {collectionContent}
            </section>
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
