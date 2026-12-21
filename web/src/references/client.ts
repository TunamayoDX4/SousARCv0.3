import type { DocumentBody, EditableBody } from '../reader/types.ts'
import type { ReferenceReply, ReferenceRequest } from './reference.worker.ts'
import type { ReferenceNode, ReferenceResult } from './types.ts'

export type Outcome = ReferenceResult | 'failed'
type Subscription = { node: ReferenceNode; publish: (value: Outcome) => void; usesRoot?: boolean }

/** One provider, one snapshot. Only newly visible nodes need a new WASM session. */
export class ReferenceClient {
  private observer?: IntersectionObserver
  private readonly waiting = new Map<Element, Subscription>()
  private readonly listeners = new Set<Subscription>()
  private readonly queued = new Set<Subscription>()
  private worker?: Worker
  private timer?: number
  private busy = false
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
      if (!this.listeners.size && !this.waiting.size) this.dispose()
    }
  }

  private enqueue(subscription: Subscription) {
    this.listeners.add(subscription)
    this.queued.add(subscription)
    if (!this.busy && this.timer === undefined) this.timer = window.setTimeout(() => this.flush(), 32)
  }

  private flush() {
    this.timer = undefined
    if (!this.queued.size) return
    const batch = [...this.queued]
    this.queued.clear()
    this.busy = true
    try {
      const snapshot = this.root
      const root = this.worker && !this.changed ? undefined : snapshot
      this.changed = false
      const worker = this.worker ??= new Worker(new URL('./reference.worker.ts', import.meta.url), { type: 'module' })
      worker.onmessage = ({ data }: MessageEvent<ReferenceReply>) => {
        if (worker !== this.worker) return
        if ('status' in data) return this.fail(data.status)
        window.clearTimeout(this.timer)
        this.busy = false
        for (const item of batch) {
          if (!this.listeners.has(item)) continue
          const result = data.results[item.node.key]
          item.usesRoot = result?.usesRoot
          if (item.usesRoot && snapshot !== this.root) this.queued.add(item)
          else item.publish(result ?? 'failed')
        }
        this.flush()
      }
      worker.onerror = worker.onmessageerror = () => this.fail(0)
      this.timer = window.setTimeout(() => this.fail(0), 30_000)
      worker.postMessage({ root, refs: batch.map(item => item.node) } satisfies ReferenceRequest)
    } catch {
      this.fail(0)
    }
  }

  private fail(status: number) {
    const failure: Outcome = status === 413 ? { blocks: [], issue: 'limit' }
      : [401, 403, 404, 409].includes(status) ? { blocks: [], issue: 'unavailable' } : 'failed'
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
    this.busy = false
    this.queued.clear()
    this.listeners.clear()
    if (this.worker) {
      this.worker.onmessage = this.worker.onmessageerror = this.worker.onerror = null
      this.worker.terminate()
      this.worker = undefined
    }
  }
}
