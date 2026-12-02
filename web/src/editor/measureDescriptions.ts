import type { DescriptionKind } from '../wasm.ts'
import type { MeasurementRequest, MeasurementReply } from './description.worker.ts'

let worker: Worker | undefined | false
let nextId = 0
const pending = new Map<number, (reply: MeasurementReply | undefined) => void>()

function useMainThread() {
  if (worker) worker.terminate()
  worker = false
  for (const resolve of pending.values()) resolve(undefined)
  pending.clear()
}

function startWorker() {
  try {
    const instance = new Worker(new URL('./description.worker.ts', import.meta.url), { type: 'module' })
    instance.onmessage = ({ data }: MessageEvent<MeasurementReply>) => {
      const resolve = pending.get(data.id)
      pending.delete(data.id)
      resolve?.(data)
    }
    instance.onerror = event => {
      event.preventDefault()
      useMainThread()
    }
    instance.onmessageerror = useMainThread
    return instance
  } catch {
    return false
  }
}

async function measure(kind: DescriptionKind, source: string) {
  worker ??= startWorker()
  const instance = worker
  if (instance) {
    const reply = await new Promise<MeasurementReply | undefined>(resolve => {
      const request: MeasurementRequest = { id: nextId++, kind, source }
      pending.set(request.id, resolve)
      try {
        instance.postMessage(request)
      } catch {
        useMainThread()
      }
    })
    if (reply) {
      if ('error' in reply) throw new Error('Description measurement failed')
      return reply.value
    }
  }
  return (await import('../wasm.ts')).measureDescription(kind, source)
}

export async function measureSummary(source: string) {
  return (await measure('summary', source)).units
}

export function measureOverview(source: string) {
  return measure('overview', source)
}
