import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { CSSProperties, KeyboardEvent } from 'react'
import { ReaderHttpError, readerRoutes } from '../reader/api.ts'
import { BookSearchClient } from '../reader/bookSearch.ts'
import { owningBook } from '../reader/documentMenu.ts'
import { ResourceStatus } from '../reader/ResourceStatus.tsx'
import { kindNames, methodNames, searchProblem, type SearchDraft } from '../reader/searchSettings.ts'
import type { SearchInput, SearchResult } from '../reader/searchTypes.ts'
import type { Entry } from '../reader/types.ts'
import { useResource } from '../reader/useResource.ts'
import { useSearchCapabilities } from '../reader/useSearchCapabilities.ts'
import type { LinkSearchProps } from './linkPicker.ts'
import { browseLinkCandidates, linkSearchInput, linkSearchLimit, searchLinkCandidates, type LinkSearchMethod } from './linkSearch.ts'
import './linkSearch.css'

const scopes = { workshop: '現在のWorkShop', book: '現在のBook', all: '全WorkShop' } as const
const kindsList = Object.keys(kindNames) as Entry['kind'][]
const methods = ['exact', 'prefix', 'partial', 'distance', 'regex', 'bm25', 'vector'] as const

function useLinkSearchResults(input: SearchInput | undefined, hidden: boolean) {
  const client = useRef<BookSearchClient>(null)
  const [attempt, setAttempt] = useState(0)
  const request = useMemo(() => input && { input, attempt }, [input, attempt])
  const [settled, setSettled] = useState<{ request: typeof request; result?: SearchResult; error?: string }>()
  const current = settled?.request === request ? settled : undefined

  useEffect(() => () => {
    client.current?.dispose()
    client.current = null
  }, [])

  useEffect(() => {
    if (!request || hidden || current) return
    const controller = new AbortController()
    const { signal } = controller
    const timer = window.setTimeout(() => {
      const search = client.current ??= new BookSearchClient()
      void search.search(request.input, signal).then(
        result => { if (!signal.aborted) setSettled({ request, result }) },
        error => {
          if (signal.aborted) return
          const invalid = error instanceof ReaderHttpError && (error.status === 400 || error.status === 422)
          setSettled({ request, error: invalid ? '検索条件を確認してください。' : 'リンク先を検索できませんでした。' })
        },
      )
    }, 200)
    return () => {
      window.clearTimeout(timer)
      controller.abort()
    }
  }, [request, hidden, current])

  return { result: current?.result, error: current?.error, pending: !!request && !current, retry: () => setAttempt(value => value + 1) }
}

export function LinkSearch({ context, hidden, onSelect, excludeKey }: LinkSearchProps) {
  const [scopeChoice, setScopeChoice] = useState<SearchDraft['scope']>()
  const [browseWorkshop, setBrowseWorkshop] = useState('')
  const [query, setQuery] = useState('')
  const [composing, setComposing] = useState(false)
  const [method, setMethod] = useState<LinkSearchMethod>('standard')
  const [kinds, setKinds] = useState(kindsList)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const selection = useRef<{ button: HTMLButtonElement; scrollTop: number }>(null)

  const sourceWorkshop = context?.entry.workshop ?? undefined
  const contextTree = context?.tree?.workshop.key === sourceWorkshop ? context?.tree : undefined
  const source = useResource('tree', sourceWorkshop && !contextTree ? readerRoutes.tree(sourceWorkshop) : null)
  const sourceTree = contextTree ?? (source.result.phase === 'ready' ? source.result.value : undefined)
  const book = useMemo(() => {
    const entry = context?.entry
    return entry?.kind === 'book' ? entry : owningBook(entry ?? null, sourceTree)
  }, [context?.entry, sourceTree])

  const scope = scopeChoice ?? (sourceWorkshop ? 'workshop' : 'all')
  const all = scope === 'all'
  const workshopKey = all ? undefined : sourceWorkshop
  const bookKey = scope === 'book' ? book?.key : undefined
  const scopeReady = all || (!!workshopKey && (scope !== 'book' || !!bookKey))
  const capabilities = useSearchCapabilities(scopeReady, workshopKey, bookKey)
  const { available } = capabilities
  const activeMethod = method !== 'standard' && available?.methods.includes(method) ? method : 'standard'

  const workshops = useResource('workshops', all ? readerRoutes.workshops : null)
  const workshopList = workshops.result.phase === 'ready' ? workshops.result.value : []
  const remote = useResource('tree', all && browseWorkshop && browseWorkshop !== sourceWorkshop
    ? readerRoutes.tree(browseWorkshop) : null)
  const browsing = all && browseWorkshop !== sourceWorkshop ? remote : source
  const tree = !all || browseWorkshop === sourceWorkshop ? sourceTree
    : remote.result.phase === 'ready' ? remote.result.value : undefined
  const browsingTree = !all || !!browseWorkshop

  const term = query.trim()
  const anchorKey = context?.entry.key
  const prepared = useMemo(() => {
    if (!available || !term || composing || !kinds.length) return {}
    try {
      return { input: linkSearchInput(term, workshopKey ?? null, bookKey, activeMethod, kinds, anchorKey, available) }
    } catch (error) {
      return { issue: searchProblem(error) }
    }
  }, [available, term, composing, kinds, workshopKey, bookKey, activeMethod, anchorKey])
  const search = useLinkSearchResults(prepared.input, hidden)
  const rows = useMemo(() => {
    if (composing || !kinds.length) return []
    const candidates = term ? (search.result ? searchLinkCandidates(search.result.hits) : [])
      : scopeReady && browsingTree && tree ? browseLinkCandidates(tree, kinds, scope === 'book' ? book ?? undefined : undefined) : []
    return excludeKey ? candidates.filter(row => row.entry.key !== excludeKey) : candidates
  }, [composing, kinds, term, search.result, scopeReady, browsingTree, tree, scope, book, excludeKey])

  useLayoutEffect(() => {
    if (hidden) return
    const previous = selection.current
    if (previous && list.current?.contains(previous.button)) {
      list.current.scrollTop = previous.scrollTop
      previous.button.focus({ preventScroll: true })
    } else {
      input.current?.focus({ preventScroll: true })
    }
  }, [hidden])

  function navigate(event: KeyboardEvent<HTMLDivElement>) {
    const { key, target, nativeEvent } = event
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return
    if (composing || nativeEvent.isComposing || nativeEvent.keyCode === 229) return
    const fromInput = target === input.current
    const fromList = target instanceof HTMLButtonElement && list.current?.contains(target)
    if (!fromInput && !fromList) return
    const buttons = Array.from(list.current?.querySelectorAll('button') ?? [])
    if (key === 'Enter' && fromInput) {
      event.preventDefault()
      if (!event.repeat) buttons[0]?.click()
    } else if (key === 'ArrowDown' || key === 'ArrowUp') {
      if (!buttons.length) return
      event.preventDefault()
      const index = fromInput ? -1 : buttons.indexOf(target as HTMLButtonElement)
      const previous = index === -1 ? buttons.at(-1) : index === 0 ? input.current : buttons[index - 1]
      const next = key === 'ArrowDown' ? buttons[index + 1] : previous
      next?.focus()
    }
  }

  let status = ''
  if (!composing && kinds.length) {
    if (!scopeReady) status = '利用できる検索範囲を選んでください。'
    else if (term && !available && !capabilities.failed) status = '利用できる検索方式を確認中…'
    else if (search.pending) status = 'リンク先を検索中…'
    else if (search.result?.incomplete) status = `検索結果 ${rows.length}件（一部）`
    else if (search.result && rows.length === linkSearchLimit) status = `検索結果 上位${linkSearchLimit}件`
    else if (search.result) status = rows.length ? `検索結果 ${rows.length}件` : '一致する文書はありません。'
    else if (!term && browsingTree && tree && !rows.length) status = '選択できる文書がありません。'
    else if (!term && all && workshops.result.phase === 'ready' && !workshopList.length) status = '閲覧できるWorkShopがありません。'
  } else if (!kinds.length) status = '文書の種類を選んでください。'

  return <div className="link-search" hidden={hidden} onKeyDown={navigate}>
    <label className="link-search__field">リンク先を検索
      <input ref={input} type="search" value={query} autoComplete="off" spellCheck={false}
        onChange={event => setQuery(event.currentTarget.value)}
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={event => {
          setQuery(event.currentTarget.value)
          setComposing(false)
        }} />
    </label>
    <div className="link-search__settings">
      <label className="link-search__field">検索範囲
        <select value={scope} onChange={event => setScopeChoice(event.currentTarget.value as SearchDraft['scope'])}>
          <option value="workshop" disabled={!sourceWorkshop}>{scopes.workshop}</option>
          <option value="book" disabled={!book}>{scopes.book}</option>
          <option value="all">{scopes.all}</option>
        </select>
      </label>
      <label className="link-search__field">検索方式
        <select value={activeMethod} disabled={!available} onChange={event => setMethod(event.currentTarget.value as LinkSearchMethod)}>
          <option value="standard">標準検索</option>
          {methods.map(name => <option key={name} value={name} disabled={!available?.methods.includes(name)}>
            {methodNames[name]}
          </option>)}
        </select>
      </label>
    </div>
    <div className="link-search__kinds" role="group" aria-label="文書の種類">
      {kindsList.map(kind => <label key={kind}>
        <input type="checkbox" checked={kinds.includes(kind)} onChange={event => {
          const checked = event.currentTarget.checked
          setKinds(previous => checked ? [...previous, kind] : previous.filter(value => value !== kind))
        }} />{kindNames[kind]}
      </label>)}
    </div>
    {!term && all && <ResourceStatus phase={workshops.result.phase} name="WorkShopの一覧" retry={workshops.retry} />}
    {!term && all && !!workshopList.length && <label className="link-search__field">閲覧するWorkShop
      <select value={browseWorkshop} onChange={event => setBrowseWorkshop(event.currentTarget.value)}>
        <option value="">WorkShopを選択</option>
        {workshopList.map(workshop => <option key={workshop.key} value={workshop.key}>
          {workshop.title} · {workshop.id}
        </option>)}
      </select>
    </label>}
    {!term && browsingTree && !tree && <ResourceStatus phase={browsing.result.phase} name="文書の一覧" retry={browsing.retry} />}
    {capabilities.failed && <div role="alert">検索方式を取得できませんでした。 <button type="button" onClick={() => {
      capabilities.retry()
      input.current?.focus()
    }}>再試行</button></div>}
    {prepared.issue && <p role="alert">{prepared.issue}</p>}
    {search.error && <div role="alert">{search.error} <button type="button" onClick={() => {
      search.retry()
      input.current?.focus()
    }}>再試行</button></div>}
    <p className="link-search__status" role="status">{status}</p>
    {!!rows.length && <ul ref={list} className="link-search__results" aria-label="リンク先の候補">
      {rows.map(({ entry, depth, snippet }) => {
        const workshop = all && term ? workshopList.find(item => item.key === entry.workshop) : undefined
        return <li key={entry.key} style={{ '--link-search-depth': Math.min(depth, 8) } as CSSProperties}>
          <button type="button" onClick={event => {
            selection.current = { button: event.currentTarget, scrollTop: list.current?.scrollTop ?? 0 }
            onSelect(entry)
          }}>
            <strong>{entry.title}</strong>
            <small>{[kindNames[entry.kind], entry.id ?? entry.key, workshop?.title].filter(Boolean).join(' · ')}</small>
            {snippet && snippet !== entry.title && <span>{snippet}</span>}
          </button>
        </li>
      })}
    </ul>}
  </div>
}
