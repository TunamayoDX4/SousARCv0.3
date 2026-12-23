import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { InspectionLocation } from '../references/inspection.ts'
import { EditorTab } from '../editor/EditorTab'
import { releaseClosedEditorTabs } from '../editor/tabLifetime.ts'
import { readerRoutes } from './api.ts'
import { collectionPreferenceKey, readCollectionDisplay, saveCollectionDisplay, type CollectionDisplay } from './collectionSettings.ts'
import { clearReadAddress, readDocumentAddress } from './documentAddress.ts'
import type { ReferenceNavigation } from './documentLink.ts'
import { applyTreeMove } from './treeMove.ts'
import { Navigation } from './Navigation'
import { readPositions, withPositions, ReadingPane } from './ReadingPane'
import { ResourceStatus } from './ResourceStatus'
import { useReaderMenus } from './ReaderMenus'
import { DocumentExportDialog } from './DocumentExportDialog'
import { PageCreationDialog } from './PageCreationDialog'
import { WindowWidget } from '../widgets/WindowWidget'
import type { TransferDialog } from './TransferDialog'
import type { Applied } from './transferApi.ts'
import { editProblem } from './transfer.ts'
import { getEditorSession } from '../editor/session.ts'
import { owningBook, type ExportTarget, type MenuTarget, type TransferRequest } from './documentMenu.ts'
import { followMovedDocuments, navigateFromMenu, type Destination, type DocumentAction } from './menuTabs.ts'
import type { LibraryWrite } from './LibraryDialog'
import type { LibraryResult } from './libraryApi.ts'
import { PaneLayout, type PaneGeometry } from './PaneLayout'
import { TabDragSurface } from './TabDragSurface'
import { canSplitPane, moveLayout, paneFor, resizeLayout, type DropTarget, type Pane } from './layout.ts'
import { TabBar } from './TabBar'
import { addTab, closeTab, consumeAnchorRequest, exitEditor, openAddressTab, openEntryTab, openInspectionTab, openPageEditorTab, readingTab, reconcileTab, reference,
  savedEditor, selectTab, restoreTabs, saveTabs, selectedEntry, updateTab,
  type AnchorRequest, type CollectionOrigin, type ReaderTab, type Search, type Tabs } from './tabs.ts'
import type { EditorTarget, Entry, TreeMove, SaveReceipt } from './types.ts'
import { useUpdateDocument } from './useEditorActions'
import { LibraryRefresh, readResource, useResource, useWorkshopTrees } from './useResource'
import { useNarrowScreen, Workspace } from './Workspace'
import { SearchForm } from './SearchForm'
import { PaneSearch } from './PaneSearch'
import { initialDraft } from './searchSettings.ts'
import './reader.css'

type PageRequest = { sourceId: number; parent: Entry; trigger: HTMLElement; fromHeader: boolean }

function TransferWindow(props: Parameters<typeof TransferDialog>[0]) {
  const [Dialog, setDialog] = useState<typeof TransferDialog>()
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    let current = true
    void import('./TransferDialog').then(
      module => { if (current) setDialog(() => module.TransferDialog) },
      () => { if (current) setFailed(true) },
    )
    return () => { current = false }
  }, [])
  if (Dialog) return <Dialog {...props} />
  return <WindowWidget mode="modal" title="文書の転送" onClose={props.close}>
    {failed ? <p role="alert">転送画面を読み込めませんでした。もう一度開いてください。</p>
      : <p role="status">転送画面を読み込み中…</p>}
  </WindowWidget>
}

export default function Reader({ owner, accountControls, batchExportEnabled = false }: {
  owner: string; accountControls: ReactNode; batchExportEnabled?: boolean
}) {
  const [incomingAddress, setIncomingAddress] = useState(() => readDocumentAddress(location.search, location.hash))
  const [addressTarget, setAddressTarget] = useState<string | null>(null)
  const [state, setState] = useState(() => {
    const restored = restoreTabs(owner)
    const active = restored.tabs.find(tab => tab.id === restored.active)
    return incomingAddress !== null && active?.selection === 'first'
      ? updateTab(restored, active.id, { selection: null }) : restored
  })
  const [exportTarget, setExportTarget] = useState<ExportTarget | null>(null)
  const [transfer, setTransfer] = useState<TransferRequest | null>(null)
  const [pageRequest, setPageRequest] = useState<PageRequest | null>(null)
  const [geometry, setGeometry] = useState<PaneGeometry>()
  const [visits, setVisits] = useState<Record<number, number>>({})
  const [refresh, setRefresh] = useState(0)
  const [orderRefresh, setOrderRefresh] = useState(0)
  const [desktopNav, setDesktopNav] = useState(true)
  const [mobileNav, setMobileNav] = useState(false)
  const narrow = useNarrowScreen()
  const navOpen = narrow ? mobileNav : desktopNav
  const reader = useRef<HTMLDivElement>(null)
  const editorSessions = useRef(new Set<string>())
  const movingWorkshops = useRef(new Set<string>())
  const focusAfterClose = useRef(false)
  const focusAfterPage = useRef<PageRequest | 'editor' | null>(null)
  const pageHandoffs = useRef(new Map<string, { key: string; forget: () => Promise<void> }>())
  const list = useResource('workshops', readerRoutes.workshops, refresh)
  const address = useResource('documentHeader', incomingAddress?.path ? readerRoutes.resolveAddress(incomingAddress.path) : null)
  const addressPhase = incomingAddress?.path === '' ? 'missing' : address.result.phase
  const workshops = list.result.phase === 'ready' ? list.result.value : []
  const byKey = new Map(workshops.map(item => [item.key, item]))
  const workshopFor = (tab: ReaderTab) => (tab.workshop ? byKey.get(tab.workshop) : undefined) ?? workshops[0]
  const treeKeys = state.tabs.map(tab => workshopFor(tab)?.key).filter((key): key is string => !!key)
  const trees = useWorkshopTrees(treeKeys)
  function metadata(tab: ReaderTab) {
    const workshop = workshopFor(tab)
    const result = workshop && trees.results.get(workshop.key)
    const tree = result?.phase === 'ready' ? result.value : undefined
    const phase = list.result.phase === 'ready' && workshop ? result?.phase ?? 'loading' : list.result.phase
    return { workshop, tree, phase, refreshFailed: result?.phase === 'ready' && result.refreshFailed, entry: phase === 'ready' ? selectedEntry(tab, tree) : null }
  }
  if (list.result.phase === 'ready') {
    const tabs = state.tabs.map(tab => {
      const { tree, phase } = metadata(tab)
      const next = reconcileTab(tab, workshops, tree)
      return next.selection && !next.editor && phase === 'missing'
        ? { ...next, selection: null, position: 0, anchorRequest: undefined, collectionView: null } : next
    })
    if (tabs.some((tab, index) => tab !== state.tabs[index])) setState({ ...state, tabs })
  }

  const byId = new Map(state.tabs.map(tab => [tab.id, tab]))
  const current = byId.get(state.active)!
  const currentInfo = metadata(current)
  const { workshop, tree, entry, phase, refreshFailed } = currentInfo
  const draft = current.searchDraft ?? initialDraft(current.search, !!workshop || list.result.phase !== 'ready')
  const bookFor = (tab: ReaderTab, info: ReturnType<typeof metadata>) =>
    owningBook(info.entry ?? tab.editor?.entry ?? null, info.tree)
    ?? (tab.showingSearch ? info.tree?.entries.find(row => row.key === tab.search?.book) : null) ?? null
  const tabLabel = (tab: ReaderTab) => {
    if (tab.editor?.mode === 'create') return '子ページ作成'
    if (tab.editor) return metadata(tab).entry?.title ?? tab.editor.entry.title
    if (tab.showingSearch && tab.search) return `検索「${tab.search.query}」`
    const { entry: target, phase } = metadata(tab)
    let label = '新しいタブ'
    if (tab.selection && phase === 'loading') label = '読み込み中…'
    if (tab.selection && phase === 'error') label = '文書一覧'
    return target?.title ?? label
  }
  const labels = new Map(state.tabs.map(tab => [tab.id, tabLabel(tab)]))

  const change = useCallback((transition: (previous: Tabs) => Tabs) => {
    const positions = readPositions(reader.current)
    setState(previous => transition(withPositions(previous, positions)))
  }, [])
  const anchorHandled = useCallback((id: number, request: AnchorRequest, position?: number) => {
    setState(previous => consumeAnchorRequest(previous, id, request, position))
  }, [])
  const updateDocument = useUpdateDocument(change)

  function requestPage(sourceId: number, parent: Entry, trigger: HTMLElement, fromHeader = false) {
    if (parent.kind === 'tag') return
    setPageRequest({ sourceId, parent, trigger, fromHeader })
  }

  function cancelPage(request: PageRequest) {
    focusAfterPage.current = request
    change(previous => selectTab(previous, request.sourceId))
    setPageRequest(null)
  }

  function openPageEditor(request: PageRequest, target: EditorTarget) {
    focusAfterPage.current = 'editor'
    change(previous => openPageEditorTab(previous, request.sourceId, target))
    setMobileNav(false)
    setPageRequest(null)
  }

  function onPageCreated(request: PageRequest, receipt: SaveReceipt, sessionId: string, forget: () => Promise<void>) {
    pageHandoffs.current.set(sessionId, { key: receipt.entry.key, forget })
    trees.refreshAfterSave(receipt.entry)
    setRefresh(value => value + 1)
    openPageEditor(request, { mode: 'update', sessionId, entry: receipt.entry })
  }

  function previewPageLink(request: PageRequest, entry: Entry, anchor: string | null) {
    change(previous => {
      const next = addTab(previous, entry.workshop, request.sourceId)
      if (next === previous) return previous
      const source = paneFor(previous.layout, request.sourceId)!
      const linked = updateTab(next, next.active, {
        selection: reference(entry), anchorRequest: anchor === null ? undefined : { anchor },
      })
      // Leave the launching pane on its previous tab while the link opens behind the modal.
      return selectTab(selectTab(linked, source.active), previous.active)
    })
  }

  async function onReorder(key: string, input: TreeMove) {
    // WorkShopを切り替えてナビが再マウントされても、同じツリーへの書き込みは重ねない。
    if (movingWorkshops.current.has(key)) throw new Error('文書ツリーの移動を処理中です。')
    movingWorkshops.current.add(key)
    try {
      await applyTreeMove(key, input, async () => {
        try {
          await trees.refreshOrder(key)
        } finally {
          setOrderRefresh(value => value + 1)
        }
      })
    } finally {
      movingWorkshops.current.delete(key)
    }
  }

  function onSaved(id: number, sessionId: string, receipt: SaveReceipt) {
    trees.refreshAfterSave(receipt.entry)
    change(previous => savedEditor(previous, id, sessionId, receipt.entry))
    setRefresh(value => value + 1)
  }
  useEffect(() => {
    function followHash() {
      const next = readDocumentAddress(location.search, location.hash)
      // An unrelated fragment does not reopen the document, but can replace a pending anchor.
      setIncomingAddress(previous => next?.anchor || previous !== null ? next : null)
    }
    window.addEventListener('hashchange', followHash)
    return () => window.removeEventListener('hashchange', followHash)
  }, [])
  useEffect(() => {
    if (incomingAddress === null || address.result.phase !== 'ready') return
    const latest = readDocumentAddress(location.search, location.hash)
    if (latest?.path !== incomingAddress.path) return
    const target = address.result.value.entry
    change(previous => openAddressTab(previous, target, latest.anchor))
    setAddressTarget(target.key)
    setIncomingAddress(null)
    setMobileNav(false)
  }, [address.result, change, incomingAddress])
  useEffect(() => {
    if (addressTarget === null || incomingAddress !== null) return
    if (!current.showingSearch && typeof current.selection === 'object' && current.selection?.key === addressTarget) return
    clearReadAddress()
    setAddressTarget(null)
  }, [addressTarget, current.selection, current.showingSearch, incomingAddress])
  useLayoutEffect(() => {
    if (focusAfterClose.current) {
      focusAfterClose.current = false
      document.getElementById(`reader-tab-${state.active}`)?.focus({ preventScroll: true })
    }
  }, [state.active, state.layout])
  useLayoutEffect(() => {
    if (pageRequest || !focusAfterPage.current) return
    const request = focusAfterPage.current
    focusAfterPage.current = null
    const tab = document.getElementById(`reader-tab-${state.active}`)
    if (request === 'editor') tab?.focus({ preventScroll: true })
    else {
      const trigger = request.trigger.isConnected ? request.trigger : request.fromHeader
        ? reader.current?.querySelector<HTMLElement>(`[data-tab="${request.sourceId}"] [data-create-child]`) : null
      trigger?.focus({ preventScroll: true })
      if (document.activeElement !== trigger) tab?.focus({ preventScroll: true })
    }
  }, [pageRequest, state.active, state.layout])
  useEffect(() => {
    editorSessions.current = releaseClosedEditorTabs(owner, editorSessions.current, state.tabs)
  }, [owner, state.tabs])
  useEffect(() => {
    function syncCollectionDefaults(event: StorageEvent) {
      if (event.key !== null && event.key !== collectionPreferenceKey(owner)) return
      const collectionDefaults = readCollectionDisplay(owner)
      setState(previous => ({ ...previous, collectionDefaults }))
    }
    window.addEventListener('storage', syncCollectionDefaults)
    return () => window.removeEventListener('storage', syncCollectionDefaults)
  }, [owner])
  useLayoutEffect(() => {
    if (saveTabs(owner, state)) {
      for (const [sessionId, handoff] of pageHandoffs.current) {
        if (!state.tabs.some(tab => tab.editor?.mode === 'update' && tab.editor.entry.key === handoff.key)) continue
        pageHandoffs.current.delete(sessionId)
        void handoff.forget().catch(() => {})
      }
    }
    const savePosition = () => saveTabs(owner, withPositions(state, readPositions(reader.current)))
    const onVisibility = () => { if (document.visibilityState === 'hidden') savePosition() }
    window.addEventListener('pagehide', savePosition)
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      window.removeEventListener('pagehide', savePosition)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [owner, state])

  function patchTab(id: number, patch: Partial<ReaderTab>) {
    change(previous => updateTab(selectTab(previous, id), id, patch))
  }
  function switchCollection(tab: ReaderTab, origin?: CollectionOrigin) {
    change(previous => {
      const source = previous.tabs.find(item => item.id === tab.id)
      if (!source || source.editor || source.showingSearch || source.selection !== tab.selection) return previous
      // 本文と一覧の切替直前に読み取ったスクロール位置を、新しい状態にも引き継ぐ。
      const view = source.collectionView
      const collectionView = origin ? { open: true, origin, top: view?.top ?? 0 } : view && { ...view, open: false }
      return updateTab(selectTab(previous, tab.id), tab.id, { collectionView })
    })
  }
  function changeCollectionDisplay(id: number, display: CollectionDisplay) {
    saveCollectionDisplay(owner, display)
    change(previous => {
      const view = previous.tabs.find(item => item.id === id)?.collectionView
      return updateTab({ ...previous, collectionDefaults: display }, id, {
        collectionDisplay: display, collectionView: view && { ...view, top: 0 },
      })
    })
  }
  const missing = useCallback((source: ReaderTab) => {
    setState(previous => {
      const tab = previous.tabs.find(item => item.id === source.id)
      if (!tab || tab.editor || tab.showingSearch !== source.showingSearch || tab.selection !== source.selection || tab.search !== source.search) return previous
      return updateTab(previous, tab.id, tab.showingSearch
        ? { search: null, searchTop: 0, showingSearch: false }
        : { selection: null, position: 0, collectionView: null })
    })
  }, [])

  function showDocumentArea() {
    if (narrow && mobileNav) {
      setMobileNav(false)
      requestAnimationFrame(() => reader.current?.querySelector<HTMLElement>(
        '[data-foreground="true"] .reader-panel:not([hidden]) > .reader-main')?.focus({ preventScroll: true }))
    }
  }
  function toggleNav(open: boolean) {
    change(previous => previous)
    if (narrow) setMobileNav(open)
    else setDesktopNav(open)
    if (open) requestAnimationFrame(() => document.querySelector<HTMLElement>('#reader-navigation button')?.focus({ preventScroll: true }))
  }
  function visit(id: number) {
    setVisits(previous => ({ ...previous, [id]: (previous[id] ?? 0) + 1 }))
    showDocumentArea()
  }
  function openEntry(tab: ReaderTab, target: Entry, anchor: string | null = null, bodySearch = false, navigation?: ReferenceNavigation) {
    change(previous => openEntryTab(previous, tab.id, target, workshopFor(tab)?.key ?? null, anchor, bodySearch, navigation))
    if (anchor === null && !tab.editor && typeof tab.selection === 'object' && tab.selection?.key === target.key) visit(tab.id)
    else showDocumentArea()
  }
  function openInspection(source: ReaderTab, entry: Entry, location: InspectionLocation, edit: boolean) {
    const editor: EditorTarget | undefined = edit ? { mode: 'update', entry, sessionId: crypto.randomUUID() } : undefined
    change(previous => openInspectionTab(previous, source.id, entry, location, editor))
    showDocumentArea()
  }
  function browse(patch: Partial<ReaderTab>) {
    change(previous => {
      const next = readingTab(previous, current.id, workshop?.key ?? null)
      return updateTab(next, next.active, patch)
    })
  }
  function submitSearch(search: Search) {
    const active = new Set<string>()
    for (const main of reader.current?.querySelectorAll<HTMLElement>('.reader-main[data-tab]') ?? []) {
      if (!main.clientHeight) continue
      const tab = byId.get(Number(main.dataset.tab))
      if (!tab || tab.showingSearch || tab.editor?.mode === 'create') continue
      const key = tab.editor?.entry.key ?? metadata(tab).entry?.key
      if (key) active.add(key)
    }
    const context = { ...search.context, active_documents: [...active] }
    browse({ search: { ...search, context }, searchDraft: draft, searchTop: 0, showingSearch: true })
    visit(current.id)
  }
  function select(id: number) {
    change(previous => selectTab(previous, id))
  }
  function move(id: number, target: DropTarget) {
    change(previous => {
      const layout = moveLayout(previous.layout, id, target)
      return layout === previous.layout ? previous : { ...previous, layout, active: id }
    })
  }
  function canSplit(id: number, edge: 'bottom' | 'right') {
    const pane = paneFor(state.layout, id)
    return !!geometry && !narrow && !!pane && canSplitPane(state.layout, pane.id, edge, geometry.size, geometry.metrics)
  }
  function menuNavigate(target: MenuTarget, action: DocumentAction, destination: Destination) {
    if (!target.entry || ((destination === 'bottom' || destination === 'right') && !canSplit(target.sourceId, destination))) return
    const source = byId.get(target.sourceId)
    if (!source) return
    const entry = target.entry
    const sessionId = crypto.randomUUID()
    change(previous => navigateFromMenu(previous, source.id, entry, target.workshop?.key ?? null, action, destination, sessionId))
    if (action === 'open' && destination === 'replace' && !source.editor && typeof source.selection === 'object'
      && source.selection?.key === entry.key) visit(source.id)
    else showDocumentArea()
  }

  async function libraryApplied(command: LibraryWrite, receipt: LibraryResult, signal: AbortSignal, sourceId?: number) {
    // Install the new tree and retarget drafts before a refresh can remove the entries from their old tree.
    const destination = command.action === 'paste' && command.target.mode === 'cut'
      ? await readResource('tree', readerRoutes.tree(command.target.workshop_key), signal) : undefined
    signal.throwIfAborted()
    trees.refreshLibrary(destination, command.action === 'create_book' || command.action === 'create_tag' ? receipt.entry : null)
    if (destination) change(previous => followMovedDocuments(previous, destination))
    if (sourceId !== undefined) {
      if (receipt.entry) {
        const entry = receipt.entry
        change(previous => navigateFromMenu(previous, sourceId, entry, entry.workshop, 'open', 'replace', ''))
        showDocumentArea()
      } else if (receipt.workshop) {
        const created = receipt.workshop
        if (!byKey.has(created.key)) list.replace([...workshops, created])
        change(previous => {
          const next = readingTab(previous, sourceId, created.key)
          return updateTab(next, next.active, { workshop: created.key, selection: null, position: 0, collectionView: null,
            search: null, showingSearch: false, searchTop: 0 })
        })
      }
    }
    setRefresh(value => value + 1)
  }

  const menus = useReaderMenus({
    batchExport: batchExportEnabled ? setExportTarget : undefined,
    canSplit, transfer: setTransfer, navigate: menuNavigate, applied: libraryApplied, createPage: requestPage,
    openLink: (id, linked, anchor) => openEntry(byId.get(id) ?? current, linked, anchor),
  })

  const transferTree = transfer?.entry?.workshop ? trees.results.get(transfer.entry.workshop) : undefined
  function transferApplied(result: Applied, sourceId: number) {
    const changed = new Set(result.changed)
    // 変更された保存済みの編集タブだけを新しいセッションで開き直す。
    const reload = new Map<string, string>()
    for (const { editor } of state.tabs) {
      if (editor?.mode === 'update' && changed.has(editor.entry.key)
        && !editProblem(getEditorSession(owner, editor).getSnapshot())) {
        reload.set(editor.sessionId, crypto.randomUUID())
      }
    }
    trees.refreshLibrary(undefined, result.entry)
    change(previous => {
      const tabs = previous.tabs.map(tab => {
        const sessionId = tab.editor && reload.get(tab.editor.sessionId)
        return sessionId && tab.editor ? { ...tab, editor: { ...tab.editor, sessionId } } : tab
      })
      return openEntryTab({ ...previous, tabs }, sourceId, result.entry, result.entry.workshop, null)
    })
    setRefresh(value => value + 1)
    setTransfer(null)
    showDocumentArea()
    menus.setNotice('「' + result.entry.title + '」のアップロードを適用しました。変更 ' + result.count + '件')
  }

  function renderPane(pane: Pane, visible: boolean) {
    const tab = byId.get(pane.active)!
    const info = metadata(tab)
    const book = bookFor(tab, info)
    const submitted = tab.showingSearch ? tab.search : null
    const draftScope = tab.searchDraft?.scope ?? initialDraft(tab.search, !!info.workshop).scope
    const clientScope = JSON.stringify([owner, tab.id, submitted ? submitted.workshop : info.workshop?.key, submitted ? submitted.book : book?.key])
    const panelId = `reader-panel-${pane.id}`
    const items = pane.tabs.map(id => ({ id, label: labels.get(id)! }))
    const viewKey = tab.showingSearch ? 'search' : info.entry?.key ?? 'empty'
    return <>
      <TabBar tabs={items} active={tab.id} paneId={pane.id} panelId={panelId} select={select} move={move}
        add={() => change(previous => addTab(previous, info.workshop?.key ?? null, tab.id))}
        close={id => {
          focusAfterClose.current = true
          change(previous => closeTab(selectTab(previous, pane.active), id))
          setVisits(previous => {
            const next = { ...previous }
            delete next[id]
            return next
          })
        }} />
      {pane.tabs.map(id => {
        const source = byId.get(id)
        const target = source?.editor
        if (!source || !target) return null
        const selected = id === tab.id
        const request = source.anchorRequest
        return <div key={target.sessionId} hidden={!selected} className="reader-panel reader-editor-panel"
          role="tabpanel" id={selected ? panelId : undefined} aria-labelledby={`reader-tab-${id}`} tabIndex={-1}>
          <div className="reader-main" data-tab={id} tabIndex={0}>
            <LibraryRefresh.Provider value={refresh}>
              <EditorTab owner={owner} target={target} active={id === current.id && visible && (!narrow || !navOpen)}
                anchorRequest={request} onAnchorHandled={request && (() => anchorHandled(id, request))}
                onSaved={receipt => onSaved(id, target.sessionId, receipt)}
                tree={metadata(source).tree} onTagCreated={tag => {
                  trees.refreshAfterSave(tag)
                  setRefresh(value => value + 1)
                }}
                onOpenLink={(entry, anchor, navigation) => openEntry(source, entry, anchor, false, navigation)}
                onInspectionOpen={(entry, location, edit) => openInspection(source, entry, location, edit)}
                onExit={() => change(previous => exitEditor(previous, id, target.sessionId))} />
            </LibraryRefresh.Provider>
          </div>
        </div>
      })}
      {!tab.editor && <PaneSearch key={clientScope} draftScope={draftScope}>
        <ReadingPane key={`${tab.id}:${viewKey}:${visits[tab.id] ?? 0}`} panelId={panelId} tab={tab} entry={info.entry}
          bookTitle={info.tree?.entries.find(row => row.key === tab.search?.book)?.title}
          workshops={workshops} visible={visible && (!narrow || !navOpen)} navOpen={navOpen}
          refresh={refresh} orderRefresh={orderRefresh}
          syncAddress={tab.id === current.id && incomingAddress === null && addressTarget !== null && addressTarget === info.entry?.key}
          menuRegion={menus.region} workshop={info.workshop ?? null}
          onCreateChild={(source, parent, trigger) => requestPage(source.id, parent, trigger, true)} onUpdate={updateDocument}
          openNav={() => { select(tab.id); toggleNav(true) }}
          onOpen={(target, anchor, bodySearch, navigation) => openEntry(tab, target, anchor, bodySearch, navigation)}
          onInspectionOpen={(entry, location, edit) => openInspection(tab, entry, location, edit)}
          onReturn={() => patchTab(tab.id, { showingSearch: true })} onMissing={missing} metadataPhase={info.phase}
          onAnchorHandled={anchorHandled}
          onCollectionView={origin => switchCollection(tab, origin)}
          onCollectionDisplay={display => changeCollectionDisplay(tab.id, display)}
          onReorder={onReorder}
          retryMetadata={list.result.phase === 'ready' && info.workshop ? () => trees.retry(info.workshop!.key) : list.retry} />
      </PaneSearch>}
    </>
  }
  return (
    <div className="reader" ref={reader}>
      <header className="reader-header">
        <strong className="reader-brand">SousARC</strong>
        <SearchForm key={current.id} draft={draft} workshop={workshop} workshops={workshops} tree={tree} book={bookFor(current, currentInfo)}
          ready={list.result.phase === 'ready'} change={searchDraft => patchTab(current.id, { searchDraft })} submit={submitSearch}
          reset={() => patchTab(current.id, { searchDraft: { ...draft, query: '' }, search: null, searchTop: 0, showingSearch: false })} />
        {accountControls}
      </header>
      {incomingAddress !== null && (addressPhase === 'loading' || addressPhase === 'error' || addressPhase === 'missing') &&
        <div className="reader-address-status">
          {addressPhase === 'loading' && <span role="status">アドレスの文書を読み込み中…</span>}
          {addressPhase === 'missing' && <span role="alert">アドレスの文書を開けませんでした。</span>}
          {addressPhase === 'error' && <>
            <span role="alert">文書のアドレスを確認できませんでした。</span>
            <button type="button" onClick={address.retry}>再試行</button>
          </>}
          <button type="button" onClick={() => {
            clearReadAddress()
            setIncomingAddress(null)
          }}>閉じる</button>
        </div>}
      <Workspace open={navOpen} narrow={narrow} nav={<>
        <div className="reader-nav-tabs" role="group" aria-label="ナビゲーションの表示">
          <button type="button" aria-pressed={!current.tags} onClick={() => patchTab(current.id, { tags: false })}>WorkShop</button>
          <button type="button" aria-pressed={current.tags} onClick={() => patchTab(current.id, { tags: true })}>Tags</button>
        </div>
        <div className="reader-nav-body" tabIndex={0} aria-label="文書ツリーの操作"
          {...menus.region(element => {
            // Descendant branches are nested inside their parents. Only the nearest row applies.
            const key = element.closest<HTMLElement>('[data-entry-key]')?.dataset.entryKey
            const target = key ? tree?.entries.find(item => item.key === key) : null
            if (key && !target) return null
            return { area: 'tree', entry: target ?? null, sourceId: current.id,
              workshop: workshop ?? null, book: owningBook(target ?? null, tree) }
          })}>
          <ResourceStatus name="WorkShop一覧" phase={list.result.phase} retry={list.retry} />
          {list.result.phase === 'ready' && !workshop && <p className="reader-status">WorkShopはありません。</p>}
          {workshop && <div className="reader-workshop-select">
            <label>
              WorkShop
              <select value={workshop.key} onChange={event => browse({
                workshop: event.target.value, selection: current.selection === null ? null : 'first',
                position: 0, search: null, searchTop: 0, showingSearch: false, collectionView: null,
              })}>
                {workshops.map(item => <option key={item.key} value={item.key}>{item.title}</option>)}
              </select>
            </label>
            <button type="button" data-reader-menu aria-label="WorkShopのメニュー" aria-haspopup="menu" title="WorkShopのメニュー">⋯</button>
          </div>}
          {workshop && <ResourceStatus name="文書ツリー" phase={refreshFailed ? 'error' : phase} retry={() => trees.retry(workshop.key)} />}
          {tree && <Navigation key={tree.workshop.key} tree={tree} showTags={current.tags} tab={current.id} open={navOpen}
            onCopyLink={menus.copyLink}
            onReorder={input => onReorder(tree.workshop.key, input)}
            current={current.showingSearch ? null : entry?.key ?? null} onOpen={target => openEntry(current, target)} />}
        </div>
      </>}>
        <PaneLayout geometry={geometry} setGeometry={setGeometry} root={state.layout} active={current.id} narrow={narrow} label={id => labels.get(id)!}
          select={select} renderPane={renderPane}
          resize={(id, ratio) => change(previous => ({ ...previous, layout: resizeLayout(previous.layout, id, ratio) }))}
          surface={(children, allowed) => <TabDragSurface allowed={allowed} move={move}>{children}</TabDragSurface>} />
      </Workspace>
      {menus.overlays}
      {batchExportEnabled && exportTarget && <DocumentExportDialog target={exportTarget} editors={{ owner, tabs: state.tabs }}
        close={() => setExportTarget(null)} notice={menus.setNotice} />}
      {transfer && <TransferWindow request={transfer} editors={{ owner, tabs: state.tabs }}
        tree={transferTree?.phase === 'ready' ? transferTree.value : undefined}
        close={() => setTransfer(null)} notice={menus.setNotice} applied={transferApplied} />}
      {pageRequest && <PageCreationDialog owner={owner} parent={pageRequest.parent} close={() => cancelPage(pageRequest)}
        onCreated={(receipt, sessionId, forget) => onPageCreated(pageRequest, receipt, sessionId, forget)}
        onRestore={target => openPageEditor(pageRequest, target)}
        onOpenLink={(linked, anchor) => previewPageLink(pageRequest, linked, anchor)} />}
      <footer className="reader-footer">
        <button type="button" aria-controls="reader-navigation" aria-expanded={navOpen}
          aria-label={`ナビゲーションを${navOpen ? '閉じる' : '開く'}`} title={`ナビゲーションを${navOpen ? '閉じる' : '開く'}`}
          onClick={() => toggleNav(!navOpen)}><span aria-hidden="true">🧭</span></button>
      </footer>
    </div>
  )
}
