import { useEffect, useState } from 'react'
import { sourceProblem } from './json.ts'
import { workshopAssetUrls } from './assets.ts'
import { loadDocument } from './document.ts'
import type { DocumentBody } from './types.ts'

type DocumentSource =
  | { status: 'loading'; document: DocumentBody | null }
  | { status: 'ready'; document: DocumentBody }
  | { status: 'error'; document: DocumentBody | null; message: string }

export function useDocumentSource(path: string, revision = 0) {
  const [result, setResult] = useState<{ requestKey: string; source: DocumentSource }>({
    requestKey: '', source: { status: 'loading', document: null },
  })
  const [retryVersion, setRetryVersion] = useState(0)
  const requestKey = JSON.stringify([path, revision, retryVersion])

  useEffect(() => {
    const controller = new AbortController()
    let active = true
    loadDocument(workshopAssetUrls, path, controller.signal)
      .then((document) => {
        if (active) setResult({ requestKey, source: { status: 'ready', document } })
      })
      .catch((cause: unknown) => {
        if (active) setResult((previous) => ({
          requestKey,
          source: {
            status: 'error',
            document: previous.source.document,
            message: sourceProblem(cause),
          },
        }))
      })
    return () => {
      active = false
      controller.abort()
    }
  }, [path, requestKey])

  function retry() {
    setRetryVersion((version) => version + 1)
  }

  // A new request is pending immediately, while editors can keep the last
  // successful source and their local draft until the response arrives.
  const source: DocumentSource = result.requestKey === requestKey
    ? result.source : { status: 'loading', document: result.source.document }
  return { source, retry }
}
