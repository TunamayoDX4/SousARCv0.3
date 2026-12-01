import { useState, type FormEvent, type ReactNode } from 'react'
import { readerRoutes } from './api.ts'
import { DocumentContent } from './DocumentContent'
import { Navigation } from './Navigation'
import { ResourceStatus } from './ResourceStatus'
import type { Entry, Workshop } from './types.ts'
import { useResource } from './useResource'
import './reader.css'

type Selection = { entry: Entry; anchor: string | null }
type Search = { query: string; workshop: string | null; revision: number }
type OpenEntry = (entry: Entry, anchor?: string | null) => void

function LinkList({ entries, onOpen }: { entries: Entry[]; onOpen: OpenEntry }) {
  return (
    <ul className="reader-links">
      {entries.map(entry => (
        <li key={entry.key}>
          <button type="button" className="reader-link" onClick={() => onOpen(entry)}>
            <strong>{entry.title}</strong>
            {entry.id && <small>{entry.id}</small>}
          </button>
        </li>
      ))}
    </ul>
  )
}

function TagDocuments({ entry, onOpen }: { entry: Entry; onOpen: OpenEntry }) {
  const { result, retry } = useResource('entries', readerRoutes.entries(entry.key))
  return (
    <section className="reader-results" aria-label="関連文書">
      <h2>関連文書</h2>
      <ResourceStatus name="関連文書" phase={result.phase} retry={retry} />
      {result.phase === 'ready' && (result.value.length > 0
        ? <LinkList entries={result.value} onOpen={onOpen} />
        : <p>関連文書はありません。</p>)}
    </section>
  )
}

function EntryView({ selection: { entry, anchor }, onOpen }: { selection: Selection; onOpen: OpenEntry }) {
  const { result, retry } = useResource('document', readerRoutes.document(entry.key))
  const body = result.phase === 'ready' ? result.value : null

  return (
    <>
      <article aria-label={entry.title} aria-busy={result.phase === 'loading'}>
        {body ? <DocumentContent body={body} anchor={anchor} /> : (
          <div className="reader-results">
            <h1>{entry.title}</h1>
            <ResourceStatus name="本文" phase={result.phase} retry={retry} />
            {result.phase === 'ready' && <p>本文はありません。</p>}
          </div>
        )}
      </article>
      {entry.kind === 'tag' && <TagDocuments entry={entry} onOpen={onOpen} />}
    </>
  )
}

function SearchResults({ search, workshops, onOpen }: {
  search: Search
  workshops: Workshop[]
  onOpen: OpenEntry
}) {
  const { result, retry } = useResource('hits', readerRoutes.hits(search.query, search.workshop))
  const workshopNames = new Map(workshops.map(workshop => [workshop.key, workshop.title]))
  const scope = search.workshop === null ? '全WorkShop' : workshopNames.get(search.workshop)

  return (
    <section className="reader-results" aria-label="検索結果" aria-busy={result.phase === 'loading'}>
      <h1>検索結果</h1>
      <p className="reader-result-context">{scope} ・ 「{search.query}」</p>
      <ResourceStatus name="検索結果" phase={result.phase} retry={retry} />
      {result.phase === 'ready' && (result.value.length ? (
        <ul className="reader-links">
          {result.value.map(({ entry, field, anchor, snippet }, index) => (
            <li key={`${entry.key}:${field}:${anchor ?? ''}:${index}`}>
              <button type="button" className="reader-link" onClick={() => onOpen(entry, anchor)}>
                <strong>{entry.title}</strong>
                {entry.workshop && search.workshop === null && (
                  <small>{workshopNames.get(entry.workshop)}</small>
                )}
                {snippet !== entry.title && <span>{snippet}</span>}
              </button>
            </li>
          ))}
        </ul>
      ) : <p role="status">一致する文書はありません。</p>)}
    </section>
  )
}

export default function Reader({ displayName, accountControls }: {
  displayName: string
  accountControls: ReactNode
}) {
  const [workshopKey, setWorkshopKey] = useState<string | null>(null)
  const [showTags, setShowTags] = useState(false)
  const [selection, setSelection] = useState<Selection | null>(null)
  const [query, setQuery] = useState('')
  const [allWorkshops, setAllWorkshops] = useState(false)
  const [search, setSearch] = useState<Search | null>(null)
  const [showSearch, setShowSearch] = useState(false)

  const workshopList = useResource('workshops', readerRoutes.workshops)
  const workshops = workshopList.result.phase === 'ready' ? workshopList.result.value : []
  const workshop = workshops.find(item => item.key === workshopKey) ?? workshops[0]
  const treeRequest = useResource('tree', workshop ? readerRoutes.tree(workshop.key) : null)
  const tree = treeRequest.result.phase === 'ready' ? treeRequest.result.value : null
  const firstEntry = tree?.entries.find(entry => entry.kind !== 'tag')
  const selected = selection ?? (firstEntry ? { entry: firstEntry, anchor: null } : null)
  const activeSearch = showSearch ? search : null

  function openEntry(entry: Entry, anchor: string | null = null) {
    if (entry.workshop !== null) setWorkshopKey(entry.workshop)
    setSelection({ entry, anchor })
    if (entry.kind !== 'tag') setShowTags(false)
    setShowSearch(false)
  }

  function switchWorkshop(key: string) {
    setWorkshopKey(key)
    setSelection(null)
    setSearch(null)
    setShowSearch(false)
  }

  function submitSearch(event: FormEvent) {
    event.preventDefault()
    const term = query.trim()
    if (!term || (!workshop && !allWorkshops)) return
    setSearch(previous => ({
      query: term,
      workshop: allWorkshops ? null : workshop.key,
      revision: (previous?.revision ?? 0) + 1,
    }))
    setShowSearch(true)
  }

  function resetSearch(event: FormEvent) {
    event.preventDefault()
    setQuery('')
    setSearch(null)
    setShowSearch(false)
  }

  return (
    <div className="reader">
      <header className="reader-header">
        <strong className="reader-brand">SousARC</strong>
        <form className="reader-search" role="search" onSubmit={submitSearch} onReset={resetSearch}>
          <input type="search" value={query} onChange={event => setQuery(event.target.value)}
            aria-label="検索語" placeholder="Search..." />
          <select aria-label="検索範囲" value={allWorkshops ? 'all' : 'current'}
            onChange={event => setAllWorkshops(event.target.value === 'all')}>
            <option value="current">現在のWorkShop</option>
            <option value="all">全WorkShop</option>
          </select>
          <button type="submit" disabled={!query.trim() || (!workshop && !allWorkshops)}>Search</button>
          <button type="reset">Reset</button>
        </form>
        <div className="reader-account">
          <span>{displayName}</span>
          {accountControls}
        </div>
      </header>
      <div className="reader-workspace">
        <nav className="reader-nav" aria-label="文書ナビゲーション">
          <div className="reader-nav-tabs" role="group" aria-label="ナビゲーションの表示">
            <button type="button" aria-pressed={!showTags} onClick={() => setShowTags(false)}>WorkShop</button>
            <button type="button" aria-pressed={showTags} onClick={() => setShowTags(true)}>Tags</button>
          </div>
          <div className="reader-nav-body">
            <ResourceStatus name="WorkShop一覧" phase={workshopList.result.phase} retry={workshopList.retry} />
            {workshopList.result.phase === 'ready' && !workshop && (
              <p className="reader-status">WorkShopはありません。</p>
            )}
            {workshop && (
              <label className="reader-workshop-select">
                WorkShop
                <select value={workshop.key} onChange={event => switchWorkshop(event.target.value)}>
                  {workshops.map(item => <option key={item.key} value={item.key}>{item.title}</option>)}
                </select>
              </label>
            )}
            <ResourceStatus name="文書ツリー" phase={treeRequest.result.phase} retry={treeRequest.retry} />
            {tree && (
              <Navigation key={tree.workshop.key} tree={tree} showTags={showTags}
                current={activeSearch ? null : selected?.entry.key ?? null} onOpen={openEntry} />
            )}
          </div>
        </nav>
        <main className="reader-main" key={activeSearch ? `search:${activeSearch.revision}` : selected?.entry.key}>
          {search && !activeSearch && (
            <div className="reader-return">
              <button type="button" onClick={() => setShowSearch(true)}>検索結果へ戻る</button>
            </div>
          )}
          {activeSearch ? <SearchResults search={activeSearch} workshops={workshops} onOpen={openEntry} />
            : selected ? <EntryView selection={selected} onOpen={openEntry} />
            : <p className="reader-status">閲覧する文書を選択してください。</p>}
        </main>
      </div>
    </div>
  )
}
