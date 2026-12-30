import { useEffect, useState } from 'react'
import { apiPath } from '../publicPath.ts'
import { ReaderHttpError } from './api.ts'
import { scopedCapabilities } from './searchSettings.ts'
import type { SearchCapabilities } from './searchTypes.ts'

export function useSearchCapabilities(ready: boolean, workshop?: string, book?: string) {
  const params = new URLSearchParams()
  if (workshop) params.set('workshop', workshop)
  if (book) params.set('book', book)
  const path = apiPath('/search/capabilities') + (params.size ? '?' + params : '')
  const [attempt, setAttempt] = useState(0)
  const [loaded, setLoaded] = useState<{ path: string; attempt: number; value?: SearchCapabilities }>()
  useEffect(() => {
    if (!ready) return
    const controller = new AbortController()
    const { signal } = controller
    async function load() {
      const reply = await fetch(path, { credentials: 'same-origin', cache: 'no-store', headers: { Accept: 'application/json' }, signal })
      signal.throwIfAborted()
      if (reply.status === 401) window.dispatchEvent(new Event('sousarc-session-expired'))
      if (!reply.ok) throw new ReaderHttpError(reply.status)
      const capabilities: SearchCapabilities = await reply.json()
      const value = scopedCapabilities(capabilities, !workshop && !book)
      if (!signal.aborted) setLoaded({ path, attempt, value })
    }
    void load().catch(() => { if (!signal.aborted) setLoaded({ path, attempt }) })
    return () => controller.abort()
  }, [ready, workshop, book, path, attempt])
  const current = ready && loaded?.path === path && loaded.attempt === attempt ? loaded : undefined
  return { available: current?.value, failed: !!current && !current.value, retry: () => setAttempt(x => x + 1) }
}
