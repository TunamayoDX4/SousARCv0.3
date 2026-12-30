import { useEffect, useState } from 'react'
import { sourceProblem } from './json.ts'
import { workshopAssetUrls } from './assets.ts'
import { loadWorkshop } from './loadWorkshop.ts'
import { createDocumentIndex } from './targets.ts'
import type { WorkshopDocuments } from './types.ts'

export function useWorkshopSource() {
  const [documents, setDocuments] = useState<WorkshopDocuments | null>(null)
  const [index, setIndex] = useState(() => createDocumentIndex([]))
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [reloadVersion, setReloadVersion] = useState(0)
  const [bodyRevision, setBodyRevision] = useState(0)

  useEffect(() => {
    const controller = new AbortController()
    let active = true
    loadWorkshop(workshopAssetUrls, controller.signal)
      .then((nextDocuments) => {
        if (!active) return
        setDocuments(nextDocuments)
        setIndex(createDocumentIndex(nextDocuments.books))
        setBodyRevision((version) => version + 1)
        setError(null)
        setIsLoading(false)
      })
      .catch((cause: unknown) => {
        if (!active) return
        setError(sourceProblem(cause))
        setIsLoading(false)
      })
    return () => {
      active = false
      controller.abort()
    }
  }, [reloadVersion])

  function reload() {
    setIsLoading(true)
    setError(null)
    setReloadVersion((version) => version + 1)
  }

  // Keep the last successful metadata, index and body revision on failure.
  return { documents, index, isLoading, error, bodyRevision, reload }
}
