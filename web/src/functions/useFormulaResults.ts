import { useEffect, useMemo, useRef, useState } from 'react'
import type { DocumentBody } from '../reader/types.ts'
import type { CalculationRequest, CalculationReply } from './formula.worker.ts'
import { containsFormulas, type Evaluation } from './values.ts'

const pending: Evaluation = {}

/** The preview overrides a single cell without mutating the editor or its history. */
export function useFormulaResults(body?: DocumentBody<boolean>, key?: string, source?: string): Evaluation {
  const request = useMemo(() => body && (key || containsFormulas(body)) ? { body, key, source } : null, [body, key, source])
  const [last, setLast] = useState<{ request: typeof request; response: Evaluation }>()
  const worker = useRef<Worker | null>(null)
  const serial = useRef(0)
  const enabled = !!request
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
    let deadline: number | undefined
    function fail() {
      worker.current?.terminate()
      worker.current = null
      window.clearTimeout(deadline)
      setLast({ request, response: { failed: true } })
    }
    const timer = window.setTimeout(() => {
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
    }, 65)
    return () => {
      window.clearTimeout(timer)
      window.clearTimeout(deadline)
      if (worker.current) worker.current.onmessage = worker.current.onerror = worker.current.onmessageerror = null
    }
  }, [request])
  return last?.request === request ? last.response : pending
}
