import { useEffect, useMemo, useRef, useState } from 'react'
import type { DocumentBody } from '../reader/types.ts'
import { useReferences } from '../references/ReferenceView.tsx'
import type { CalculationRequest, CalculationReply } from './formula.worker.ts'
import { containsFormulas, type Evaluation } from './values.ts'

const pending: Evaluation = {}
const failed: Evaluation = { failed: true }

/** Trial expressions apply to one cell or output of this draft only. */
export function useFormulaResults(body?: DocumentBody<boolean>, key?: string, source?: string): Evaluation {
  const references = useReferences()
  // Before v13 a formula cannot read a reference. Transfer previews have
  // no client and always stay on the local-only evaluator.
  const client = body && body.schema_version >= 13 ? references?.client : undefined
  const expired = references?.expired
  const request = useMemo(() => !expired && body && (key || containsFormulas(body)) ? { body, key, source } : null,
    [body, key, source, client, expired])
  const [last, setLast] = useState<{ request: typeof request; response: Evaluation }>()
  const worker = useRef<Worker | null>(null)
  const serial = useRef(0)
  const enabled = !!request && !client
  useEffect(() => () => {
    worker.current?.terminate()
    worker.current = null
  }, [enabled])
  useEffect(() => {
    if (!request) {
      setLast(undefined)
      return
    }
    const id = ++serial.current
    let cancel: (() => void) | undefined
    let deadline: number | undefined
    function fail() {
      worker.current?.terminate()
      worker.current = null
      window.clearTimeout(deadline)
      setLast({ request, response: failed })
    }
    const local = () => {
      try {
        const instance = worker.current ??= new Worker(new URL('./formula.worker.ts', import.meta.url), { type: 'module' })
        instance.onmessage = ({ data }: MessageEvent<CalculationReply>) => {
          if (data.id !== id) return
          window.clearTimeout(deadline)
          setLast({ request, response: data })
        }
        instance.onerror = fail
        instance.onmessageerror = fail
        deadline = window.setTimeout(fail, 10_000)
        instance.postMessage({ ...request, id } satisfies CalculationRequest)
      } catch { fail() }
    }
    const timer = window.setTimeout(() => {
      if (!client) return local()
      cancel = client.calculate({ key: request.key, source: request.source, draft: request.body }, response => {
        // A single trial expression has no independent results to recover.
        if (request.key || !response.failed) return setLast({ request, response })
        // Discard the entire linked snapshot. The local evaluator only sees
        // authored inputs and reports errors on reads of unresolved references.
        setLast(undefined)
        local()
      })
    }, 65)
    return () => {
      cancel?.()
      window.clearTimeout(timer)
      window.clearTimeout(deadline)
      if (worker.current) worker.current.onmessage = worker.current.onerror = worker.current.onmessageerror = null
    }
  }, [request, client])
  return expired ? failed : last?.request === request ? last.response : pending
}
