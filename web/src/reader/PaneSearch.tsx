import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import { BookSearchClient } from './bookSearch.ts'
import { ReaderHttpError, readerRoutes } from './api.ts'
import { readResource } from './useResource'
import { searchInput, type Search, type SearchDraft } from './searchSettings.ts'
import type { SearchHit, SearchInput, SearchResult } from './searchTypes.ts'

type RunSearch = (input: SearchInput, signal: AbortSignal) => Promise<SearchResult>
const Client = createContext<RunSearch | null>(null)

// The provider lives above the keyed document view. Successive searches of the
// same Book share its worker, while changing pane scope releases the snapshot.
export function PaneSearch({ children, draftScope }: { children: ReactNode; draftScope: SearchDraft['scope'] }) {
  const [session] = useState(() => {
    let client: BookSearchClient | undefined
    return {
      run: (input: SearchInput, signal: AbortSignal) => (client ??= new BookSearchClient()).search(input, signal),
      dispose() { client?.dispose(); client = undefined },
    }
  })
  useEffect(() => () => session.dispose(), [session, draftScope])
  return <Client.Provider value={session.run}>{children}</Client.Provider>
}

export type VisibleHit = Omit<SearchHit, 'score'> & { score?: number }
type Results = { phase: 'ready'; value: { hits: VisibleHit[]; incomplete: boolean } }
  | { phase: 'error' | 'missing' | 'loading' | 'idle'; message?: string }

export function useSearchResults(search: Search | null, refresh: number, orderRefresh: number) {
  const run = useContext(Client)
  const [attempt, setAttempt] = useState(0)
  const request = useMemo(() => ({ search, refresh, orderRefresh, attempt }), [search, refresh, orderRefresh, attempt])
  const [settled, setSettled] = useState<{ request: typeof request; result: Results }>()
  useEffect(() => {
    const search = request.search
    if (!search || !run) return
    const controller = new AbortController()
    const { signal } = controller
    async function load(search: Search, run: RunSearch) {
      if (search.settings) return run(searchInput({ ...search, settings: search.settings }), signal)
      return { hits: await readResource('hits', readerRoutes.hits(search.query, search.workshop), signal), incomplete: false }
    }
    void load(search, run).then(value => {
      if (!signal.aborted) setSettled({ request, result: { phase: 'ready', value } })
    }).catch(error => {
      if (signal.aborted) return
      const status = error instanceof ReaderHttpError && error.status
      const result: Results = { phase: status === 404 ? 'missing' : 'error',
        message: status === 400 || status === 422 ? '検索条件を確認してください。' : undefined }
      setSettled({ request, result })
    })
    return () => controller.abort()
  }, [request, run])
  const pending = !!search && settled?.request !== request
  // A refreshed reference may have changed or become unreadable.
  const refreshing = search?.settings?.resolution !== 'resolved' && settled?.request.search === search && settled?.result.phase === 'ready'
    && (settled.request.refresh !== refresh || settled.request.orderRefresh !== orderRefresh)
  const result: Results = settled && (settled.request === request || refreshing)
    ? settled.result : { phase: search ? 'loading' : 'idle' }
  return { result, pending, retry: () => setAttempt(previous => previous + 1) }
}
