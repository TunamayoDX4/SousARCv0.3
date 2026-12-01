import { useCallback, useLayoutEffect, useRef, useState, type FormEvent, type ReactNode } from 'react'
import { readerRoutes } from './api.ts'
import { Navigation } from './Navigation'
import { capturePosition, ReadingPane } from './ReadingPane'
import { ResourceStatus } from './ResourceStatus'
import { TabBar } from './TabBar'
import { addTab, closeTab, reconcileTab, reference, restoreTabs, saveTabs, selectedEntry, updateTab,
  type ReaderTab, type Search, type Tabs } from './tabs.ts'
import type { Entry, Workshop } from './types.ts'
import { useResource, useWorkshopTrees } from './useResource'
import { useNarrowScreen, Workspace } from './Workspace'
import './reader.css'

function SearchForm({ search, workshop, submit, reset }: {
  search: Search | null; workshop?: Workshop; submit: (search: Search) => void; reset: () => void
}) {
  const [query, setQuery] = useState(search?.query ?? '')
  const [all, setAll] = useState(search?.workshop === null)
  function onSubmit(event: FormEvent) {
    event.preventDefault()
    const term = query.trim()
    if (term && (all || workshop)) submit({ query: term, workshop: all ? null : workshop!.key })
  }
  return (
    <form className="reader-search" role="search" onSubmit={onSubmit} onReset={event => {
      event.preventDefault()
      setQuery('')
      reset()
    }}>
      <input type="search" value={query} onChange={event => setQuery(event.target.value)} aria-label="検索語" placeholder="Search..." />
      <select aria-label="検索範囲" value={all ? 'all' : 'current'} onChange={event => setAll(event.target.value === 'all')}>
        <option value="current">現在のWorkShop</option>
        <option value="all">全WorkShop</option>
      </select>
      <button type="submit" disabled={!query.trim() || (!workshop && !all)}>Search</button>
      <button type="reset">Reset</button>
    </form>
  )
}

export default function Reader({ owner, displayName, accountControls }: {
  owner: string; displayName: string; accountControls: ReactNode
}) {
  const [state, setState] = useState(() => restoreTabs(owner))
  const [visit, setVisit] = useState(0)
  const [desktopNav, setDesktopNav] = useState(true)
  const [mobileNav, setMobileNav] = useState(false)
  const narrow = useNarrowScreen()
  const navOpen = narrow ? mobileNav : desktopNav
  const pane = useRef<HTMLElement>(null)
  const list = useResource('workshops', readerRoutes.workshops)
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
    return { workshop, tree, phase, entry: phase === 'ready' ? selectedEntry(tab, tree) : null }
  }
  if (list.result.phase === 'ready') {
    const tabs = state.tabs.map(tab => {
      const { tree, phase } = metadata(tab)
      const next = reconcileTab(tab, workshops, tree)
      return next.selection && phase === 'missing' ? { ...next, selection: null, position: 0 } : next
    })
    if (tabs.some((tab, index) => tab !== state.tabs[index])) setState({ ...state, tabs })
  }

  const current = state.tabs.find(tab => tab.id === state.active)!
  const { workshop, tree, entry, phase } = metadata(current)
  const tabItems = state.tabs.map(tab => {
    if (tab.showingSearch && tab.search) return { id: tab.id, label: `検索「${tab.search.query}」` }
    const { entry: target, phase } = metadata(tab)
    let label = '新しいタブ'
    if (tab.selection && phase === 'loading') label = '読み込み中…'
    if (tab.selection && phase === 'error') label = '文書一覧'
    return { id: tab.id, label: target?.title ?? label }
  })

  const change = useCallback((transition: (previous: Tabs) => Tabs) => {
    setState(previous => transition(capturePosition(previous, pane.current)))
  }, [])
  useLayoutEffect(() => {
    saveTabs(owner, state)
    const savePosition = () => saveTabs(owner, capturePosition(state, pane.current))
    const onVisibility = () => { if (document.visibilityState === 'hidden') savePosition() }
    window.addEventListener('pagehide', savePosition)
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      window.removeEventListener('pagehide', savePosition)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [owner, state])

  function patchCurrent(patch: Partial<ReaderTab>) {
    change(previous => updateTab(previous, previous.active, patch))
  }
  const missing = useCallback((source: ReaderTab) => {
    setState(previous => {
      const tab = previous.tabs.find(item => item.id === source.id)
      if (!tab || tab.showingSearch !== source.showingSearch || tab.selection !== source.selection || tab.search !== source.search) return previous
      return updateTab(previous, tab.id, tab.showingSearch
        ? { search: null, searchTop: 0, showingSearch: false } : { selection: null, position: 0 })
    })
  }, [])

  function showDocumentArea() {
    if (narrow && mobileNav) {
      setMobileNav(false)
      requestAnimationFrame(() => pane.current?.querySelector<HTMLElement>('[role="tabpanel"]')?.focus({ preventScroll: true }))
    }
  }
  function toggleNav(open: boolean) {
    change(previous => previous)
    if (narrow) setMobileNav(open)
    else setDesktopNav(open)
    if (open) requestAnimationFrame(() => document.querySelector<HTMLElement>('#reader-navigation button')?.focus({ preventScroll: true }))
  }
  function openEntry(target: Entry, anchor: string | null = null) {
    patchCurrent({ selection: reference(target), workshop: target.workshop ?? workshop?.key ?? null,
      position: anchor ?? 0, showingSearch: false, tags: target.kind === 'tag' && current.tags })
    setVisit(previous => previous + 1)
    showDocumentArea()
  }
  function submitSearch(search: Search) {
    patchCurrent({ search, searchTop: 0, showingSearch: true })
    setVisit(previous => previous + 1)
    showDocumentArea()
  }
  const viewKey = current.showingSearch ? 'search' : entry?.key ?? 'empty'
  return (
    <div className="reader">
      <header className="reader-header">
        <strong className="reader-brand">SousARC</strong>
        <SearchForm key={current.id} search={current.search} workshop={workshop} submit={submitSearch}
          reset={() => patchCurrent({ search: null, searchTop: 0, showingSearch: false })} />
        <div className="reader-account">
          <span className="reader-user" title={displayName}>{displayName}</span>
          {accountControls}
        </div>
      </header>
      <Workspace open={navOpen} narrow={narrow} nav={<>
        <div className="reader-nav-tabs" role="group" aria-label="ナビゲーションの表示">
          <button type="button" aria-pressed={!current.tags} onClick={() => patchCurrent({ tags: false })}>WorkShop</button>
          <button type="button" aria-pressed={current.tags} onClick={() => patchCurrent({ tags: true })}>Tags</button>
        </div>
        <div className="reader-nav-body">
          <ResourceStatus name="WorkShop一覧" phase={list.result.phase} retry={list.retry} />
          {list.result.phase === 'ready' && !workshop && <p className="reader-status">WorkShopはありません。</p>}
          {workshop && <label className="reader-workshop-select">
            WorkShop
            <select value={workshop.key} onChange={event => patchCurrent({
              workshop: event.target.value, selection: current.selection === null ? null : 'first',
              position: 0, search: null, searchTop: 0, showingSearch: false,
            })}>
              {workshops.map(item => <option key={item.key} value={item.key}>{item.title}</option>)}
            </select>
          </label>}
          {workshop && <ResourceStatus name="文書ツリー" phase={phase} retry={() => trees.retry(workshop.key)} />}
          {tree && <Navigation key={tree.workshop.key} tree={tree} showTags={current.tags}
            current={current.showingSearch ? null : entry?.key ?? null} onOpen={openEntry} />}
        </div>
      </>}>
        <TabBar tabs={tabItems} active={current.id} select={id => change(previous => ({ ...previous, active: id }))}
          add={() => change(previous => addTab(previous, workshop?.key ?? null))}
          close={id => change(previous => closeTab(previous, id))} />
        <ReadingPane key={`${current.id}:${viewKey}:${visit}`} paneRef={pane} tab={current} entry={entry}
          workshops={workshops} visible={!narrow || !navOpen} navOpen={navOpen} openNav={() => toggleNav(true)}
          onOpen={openEntry} onReturn={() => patchCurrent({ showingSearch: true })} onMissing={missing}
          metadataPhase={phase}
          retryMetadata={list.result.phase === 'ready' && workshop ? () => trees.retry(workshop.key) : list.retry} />
      </Workspace>
      <footer className="reader-footer">
        <button type="button" aria-controls="reader-navigation" aria-expanded={navOpen}
          aria-label={`ナビゲーションを${navOpen ? '閉じる' : '開く'}`} title={`ナビゲーションを${navOpen ? '閉じる' : '開く'}`}
          onClick={() => toggleNav(!navOpen)}><span aria-hidden="true">🧭</span></button>
      </footer>
    </div>
  )
}
