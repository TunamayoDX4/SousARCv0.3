import type { DocumentBody, EditableBody } from '../reader/types.ts'
import { reportSource, SourceChanges, watchSources } from './observations.ts'
import type { ReferenceReply, ReferenceRequest } from './reference.worker.ts'
import type { ReferenceNode, ReferenceResult } from './types.ts'

export type Outcome = ReferenceResult | 'failed'
const unavailable: ReferenceResult = { blocks: [], issue: 'unavailable' }
type Subscription = {
  node: ReferenceNode
  publish: (value: Outcome) => void
  usesRoot?: boolean
  dependencies?: Map<string, string>
}

/** One provider, one snapshot. Only newly visible nodes need a new WASM session. */
export class ReferenceClient {
  private observer?: IntersectionObserver
  private readonly waiting = new Map<Element, Subscription>()
  private readonly listeners = new Set<Subscription>()
  private readonly queued = new Set<Subscription>()
  private worker?: Worker
  private timer?: number
  private pending?: SourceChanges
  private stopWatching?: () => void
  private readonly cached = new Map<string, string>()
  private root: Required<ReferenceRequest>['root']
  private changed = false

  constructor(documentKey: string, body: DocumentBody<boolean>) {
    // v11 is decoded with all keys, as are editable snapshots used for previews.
    this.root = { documentKey, body: body as EditableBody }
  }

  // Keep the worker and its authorized sources while typing. Only local
  // results and paths returning to this draft depend on the edited root.
  updateDraft(body: DocumentBody<boolean>) {
    if (this.root.body === body) return
    this.root = { ...this.root, body: body as EditableBody }
    this.changed = true
    for (const item of this.listeners) {
      if (item.usesRoot) this.enqueue(item)
    }
  }

  subscribe(element: Element, node: ReferenceNode, immediate: boolean, publish: Subscription['publish']) {
    // The provider owns the worker. A keyed preview can briefly have no
    // subscribers, e.g. during IME composition or a numeric field edit.
    this.stopWatching ??= watchSources((key, version) => this.observe(key, version))
    const subscription = { node, publish }
    if (immediate || typeof IntersectionObserver === 'undefined') {
      this.enqueue(subscription)
    } else {
      this.observer ??= new IntersectionObserver(entries => {
        for (const entry of entries) {
          const visible = this.waiting.get(entry.target)
          if (visible && entry.isIntersecting) {
            this.waiting.delete(entry.target)
            this.observer?.unobserve(entry.target)
            this.enqueue(visible)
          }
        }
      })
      this.waiting.set(element, subscription)
      this.observer.observe(element)
    }
    return () => {
      this.observer?.unobserve(element)
      this.waiting.delete(element)
      this.listeners.delete(subscription)
      this.queued.delete(subscription)
    }
  }

  private observe(key: string, version?: string) {
    this.pending?.record(key, version)
    for (const item of this.listeners) {
      const revoked = !version && item.node.ref.document === key && this.queued.has(item)
      if (revoked || (item.dependencies?.has(key) && item.dependencies.get(key) !== version)) this.invalidate(item)
    }
    if (!this.pending && this.cached.has(key) && this.cached.get(key) !== version) this.dropWorker()
  }

  private invalidate(item: Subscription) {
    item.usesRoot = false
    item.dependencies = undefined
    this.queued.delete(item)
    item.publish(unavailable)
  }

  private enqueue(subscription: Subscription) {
    this.listeners.add(subscription)
    this.queued.add(subscription)
    if (!this.pending && this.timer === undefined) this.timer = window.setTimeout(() => this.flush(), 32)
  }

  private flush() {
    this.timer = undefined
    if (!this.queued.size) return
    const batch = [...this.queued]
    this.queued.clear()
    const changes = this.pending = new SourceChanges()
    try {
      const snapshot = this.root
      const root = this.worker && !this.changed ? undefined : snapshot
      this.changed = false
      const worker = this.worker ??= new Worker(new URL('./reference.worker.ts', import.meta.url), { type: 'module' })
      worker.onmessage = ({ data }: MessageEvent<ReferenceReply>) => {
        if (worker !== this.worker || this.pending !== changes) return
        if ('denied' in data) return data.denied.forEach(key => reportSource(key))
        if ('status' in data) return this.fail(data.status, batch)
        window.clearTimeout(this.timer)
        for (const [key, version] of Object.entries(data.versions)) {
          this.cached.set(key, version)
          if (!changes.rejects(key, version)) reportSource(key, version)
        }
        this.pending = undefined
        if ([...this.cached].some(([key, version]) => changes.rejects(key, version))) this.dropWorker()
        for (const item of batch) {
          if (!this.listeners.has(item)) continue
          const keys = data.dependencies[item.node.key]
          if (keys.some(key => changes.rejects(key, data.versions[key]))) {
            this.invalidate(item)
            continue
          }
          item.dependencies = new Map(keys.map(key => [key, data.versions[key]]))
          const result = data.results[item.node.key]
          item.usesRoot = result?.usesRoot
          if (item.usesRoot && snapshot !== this.root) this.queued.add(item)
          else item.publish(result ?? 'failed')
        }
        this.flush()
      }
      worker.onerror = worker.onmessageerror = () => this.fail(0, batch)
      this.timer = window.setTimeout(() => this.fail(0, batch), 30_000)
      worker.postMessage({ root, refs: batch.map(item => item.node) } satisfies ReferenceRequest)
    } catch {
      this.fail(0, batch)
    }
  }

  private fail(status: number, batch: Subscription[]) {
    if ([403, 404, 409].includes(status)) {
      // The worker already reported the denied keys. Keep other completed
      // batches and do not automatically resubmit the failed batch.
      for (const item of batch) if (this.listeners.has(item)) this.invalidate(item)
      window.clearTimeout(this.timer)
      this.pending = undefined
      this.dropWorker()
      this.flush()
      return
    }
    const failure: Outcome = status === 413 ? { blocks: [], issue: 'limit' }
      : status === 401 ? unavailable : 'failed'
    for (const item of this.listeners) item.publish(failure)
    for (const item of this.waiting.values()) item.publish(failure)
    this.dispose()
    if (status === 401) window.dispatchEvent(new Event('sousarc-session-expired'))
  }

  dispose() {
    this.observer?.disconnect()
    this.observer = undefined
    this.waiting.clear()
    window.clearTimeout(this.timer)
    this.timer = undefined
    this.pending = undefined
    this.stopWatching?.()
    this.stopWatching = undefined
    this.queued.clear()
    this.listeners.clear()
    this.dropWorker()
  }

  private dropWorker() {
    this.cached.clear()
    if (this.worker) {
      this.worker.onmessage = this.worker.onmessageerror = this.worker.onerror = null
      this.worker.terminate()
      this.worker = undefined
    }
  }
}
