import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react'
import { createReaderApi, ReaderHttpError, readerRoutes, type ReaderPayload } from './api.ts'
import { applySavedEntry } from './tree.ts'
import type { Entry, Tree } from './types.ts'

export const readResource = createReaderApi(async (kind, bytes) => (await import('../wasm.ts')).decode(kind, bytes))

type Result<T> = { phase: 'ready'; value: T } | { phase: 'error' | 'missing' }

function failure(error: unknown): { phase: 'missing' | 'error' } {
  return { phase: error instanceof ReaderHttpError && error.status === 404 ? 'missing' : 'error' }
}

// The editor reads its header independently of ReadingPane.
export const LibraryRefresh = createContext(0)

export function useResource<K extends keyof ReaderPayload>(kind: K, path: string | null, version?: number, orderRefresh = 0,
  load: (kind: K, path: string, signal: AbortSignal) => Promise<ReaderPayload[K]> = readResource) {
  const libraryRefresh = useContext(LibraryRefresh)
  const refresh = version ?? libraryRefresh
  const [attempt, setAttempt] = useState(0)
  const request = useMemo(() => ({ kind, path, attempt, refresh, orderRefresh, load }), [kind, path, attempt, refresh, orderRefresh, load])
  const [settled, setSettled] = useState<{
    request: typeof request
    result: Result<ReaderPayload[K]>
  }>()

  useEffect(() => {
    if (request.path === null) return
    const controller = new AbortController()
    const { signal } = controller
    void request.load(request.kind, request.path, signal).then(
      value => {
        if (!signal.aborted) setSettled({ request, result: { phase: 'ready', value } })
      },
      error => {
        if (signal.aborted) return
        setSettled(previous => {
          if (previous?.result.phase === 'ready' && previous.request.path === request.path
            && previous.request.kind === request.kind && previous.request.attempt === request.attempt
            && previous.request.refresh === request.refresh && previous.request.orderRefresh !== request.orderRefresh) {
            return { request, result: previous.result }
          }
          return { request, result: failure(error) }
        })
      },
    )
    return () => controller.abort()
  }, [request])

  // 保存後の再取得中も同じ文書を表示してスクロール位置を保つ。
  const refreshing = settled?.result.phase === 'ready' && settled.request.kind === kind
    && settled.request.path === path && (settled.request.refresh !== refresh || settled.request.orderRefresh !== orderRefresh)
  const result: Result<ReaderPayload[K]> | { phase: 'idle' | 'loading' } =
    settled?.request === request || refreshing ? settled.result : { phase: path === null ? 'idle' : 'loading' }
  return {
    result,
    replace: (value: ReaderPayload[K]) => setSettled({ request, result: { phase: 'ready', value } }),
    retry: () => setAttempt(previous => previous + 1),
  }
}

type TreeResult = { phase: 'ready'; value: Tree; refreshFailed?: boolean } | { phase: 'error' | 'missing' }

// 表示に使うWorkShopごとにツリーを1件取得し、ナビと復元したタブ名で共用する。
export function useWorkshopTrees(keys: string[]) {
  const [results, setResults] = useState<ReadonlyMap<string, TreeResult>>(() => new Map())
  const requests = useRef(new Map<string, AbortController>())
  const signature = [...new Set(keys)].sort().join(',')

  const load = useCallback(async (key: string, saved?: Entry, afterMove = false) => {
    requests.current.get(key)?.abort()
    const controller = new AbortController()
    requests.current.set(key, controller)
    setResults(previous => {
      const result = previous.get(key)
      if (!result || afterMove) return previous
      if (result.phase === 'ready') {
        if (!saved && !result.refreshFailed) return previous
        const value = saved ? applySavedEntry(result.value, saved) : result.value
        return new Map(previous).set(key, { phase: 'ready', value })
      }
      const next = new Map(previous)
      next.delete(key)
      return next
    })
    try {
      const tree = await readResource('tree', readerRoutes.tree(key), controller.signal)
      if (!controller.signal.aborted) setResults(previous => new Map(previous).set(key, { phase: 'ready', value: tree }))
    } catch (error) {
      if (controller.signal.aborted) return
      if (afterMove) throw error
      const failed = failure(error)
      setResults(previous => {
        const cached = previous.get(key)
        const result = failed.phase === 'error' && cached?.phase === 'ready'
          ? { ...cached, refreshFailed: true } : failed
        return new Map(previous).set(key, result)
      })
    }
  }, [])

  useEffect(() => {
    const needed = new Set(signature ? signature.split(',') : [])
    for (const [key, controller] of requests.current) {
      if (!needed.has(key)) {
        controller.abort()
        requests.current.delete(key)
      }
    }
    setResults(previous => [...previous.keys()].some(key => !needed.has(key))
      ? new Map([...previous].filter(([key]) => needed.has(key))) : previous)
    for (const key of needed) if (!requests.current.has(key)) load(key)
  }, [signature, load])

  useEffect(() => {
    const pending = requests.current
    return () => {
      for (const controller of pending.values()) controller.abort()
      pending.clear()
    }
  }, [])
  function refreshAfterSave(entry: Entry) {
    if (entry.workshop && requests.current.has(entry.workshop)) load(entry.workshop, entry)
  }
  async function refreshOrder(key: string) {
    if (requests.current.has(key)) await load(key, undefined, true)
  }
  function refreshLibrary(destination?: Tree, created?: Entry | null) {
    for (const [key, current] of requests.current) {
      if (destination?.workshop.key === key) {
        current.abort()
        setResults(previous => new Map(previous).set(key, { phase: 'ready', value: destination }))
      } else void load(key, created?.workshop === key ? created : undefined)
    }
  }
  return { results, retry: load, refreshAfterSave, refreshOrder, refreshLibrary }
}
