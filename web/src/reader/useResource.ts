import { useEffect, useMemo, useState } from 'react'
import { decode } from '../wasm'
import { createReaderApi, type ReaderPayload } from './api.ts'

const get = createReaderApi(decode)

type Result<T> = { phase: 'ready'; value: T } | { phase: 'error' }

export function useResource<K extends keyof ReaderPayload>(kind: K, path: string | null) {
  const [attempt, setAttempt] = useState(0)
  const request = useMemo(() => ({ kind, path, attempt }), [kind, path, attempt])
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
      () => {
        if (!signal.aborted) setSettled({ request, result: { phase: 'error' } })
      },
    )
    return () => controller.abort()
  }, [request])

  const result: Result<ReaderPayload[K]> | { phase: 'idle' | 'loading' } =
    settled?.request === request ? settled.result : { phase: path === null ? 'idle' : 'loading' }
  return {
    result,
    retry: () => setAttempt(previous => previous + 1),
  }
}
