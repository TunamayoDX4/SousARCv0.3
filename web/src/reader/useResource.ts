import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { createReaderApi, ReaderHttpError, readerRoutes, type ReaderPayload } from './api.ts'
import { applySavedEntry } from './tree.ts'
import type { Entry, Tree } from './types.ts'

const get = createReaderApi(async (kind, bytes) => (await import('../wasm.ts')).decode(kind, bytes))

type Result<T> = { phase: 'ready'; value: T } | { phase: 'error' | 'missing' }

function failure(error: unknown): { phase: 'missing' | 'error' } {
  return { phase: error instanceof ReaderHttpError && error.status === 404 ? 'missing' : 'error' }
}

export function useResource<K extends keyof ReaderPayload>(kind: K, path: string | null, refresh = 0) {
  const [attempt, setAttempt] = useState(0)
  const request = useMemo(() => ({ kind, path, attempt, refresh }), [kind, path, attempt, refresh])
  const [settled, setSettled] = useState<{
    request: typeof request
    result: Result<ReaderPayload[K]>
  }>()

  useEffect(() => {
    if (request.path === null) return
    const controller = new AbortController()
    const { signal } = controller
    void get(request.kind, request.path, signal).then(
      value => {
        if (!signal.aborted) setSettled({ request, result: { phase: 'ready', value } })
      },
      error => {
        if (!signal.aborted) setSettled({ request, result: failure(error) })
      },
    )
    return () => controller.abort()
  }, [request])

  // 保存後の再取得中も同じ文書を表示してスクロール位置を保つ。
  const refreshing = settled?.result.phase === 'ready' && settled.request.kind === kind
    && settled.request.path === path && settled.request.refresh !== refresh
  const result: Result<ReaderPayload[K]> | { phase: 'idle' | 'loading' } =
    settled?.request === request || refreshing ? settled.result : { phase: path === null ? 'idle' : 'loading' }
  return {
    result,
    retry: () => setAttempt(previous => previous + 1),
  }
}

// 表示に使うWorkShopごとにツリーを1件取得し、ナビと復元したタブ名で共用する。
export function useWorkshopTrees(keys: string[]) {
  const [results, setResults] = useState<ReadonlyMap<string, Result<Tree>>>(() => new Map())
  const requests = useRef(new Map<string, AbortController>())
  const signature = [...new Set(keys)].sort().join(',')

  const load = useCallback((key: string, saved?: Entry) => {
    requests.current.get(key)?.abort()
    const controller = new AbortController()
    requests.current.set(key, controller)
    setResults(previous => {
      if (!previous.has(key)) return previous
      const next = new Map(previous)
      const result = previous.get(key)
      if (saved && result?.phase === 'ready') next.set(key, { phase: 'ready', value: applySavedEntry(result.value, saved) })
      else next.delete(key)
      return next
    })
    function settle(result: Result<Tree>) {
      if (!controller.signal.aborted) setResults(previous => new Map(previous).set(key, result))
    }
    void get('tree', readerRoutes.tree(key), controller.signal).then(
      value => settle({ phase: 'ready', value }), error => settle(failure(error)),
    )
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
  return { results, retry: load, refreshAfterSave }
}
