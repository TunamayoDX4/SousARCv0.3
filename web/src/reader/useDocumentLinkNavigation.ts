import { useEffect, useState } from 'react'
import { readerRoutes } from './api.ts'
import type { Entry } from './types.ts'
import { useResource } from './useResource.ts'

export type OpenLinkedEntry = (entry: Entry, anchor: string | null) => void

export function useDocumentLinkNavigation(onOpen?: OpenLinkedEntry) {
  const [link, setLink] = useState<{ key: string; anchor: string | null } | null>(null)
  const destination = useResource('documentHeader', link && onOpen ? readerRoutes.documentHeader(link.key) : null)
  useEffect(() => {
    if (link && onOpen && destination.result.phase === 'ready') {
      onOpen(destination.result.value.entry, link.anchor)
      setLink(null)
    }
  }, [link, destination.result, onOpen])

  return {
    follow: onOpen ? (key: string, anchor: string | null) => setLink({ key, anchor }) : undefined,
    phase: link ? destination.result.phase : 'idle' as const,
    retry: destination.retry,
  }
}
