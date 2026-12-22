import type { Evaluation } from '../functions/values.ts'
import type { DocumentBody, EditableBody } from '../reader/types.ts'
import { reportSource, SourceChanges, watchSources } from './observations.ts'
import type { Calculation, ReferenceReply, ReferenceRequest } from './reference.worker.ts'
import type { AnyReferenceNode, ReferenceResult } from './types.ts'

export type Outcome = ReferenceResult | 'failed' | undefined
const unavailable: ReferenceResult = { blocks: [], issue: 'unavailable' }
type Display = { node: AnyReferenceNode; publish: (value: Outcome) => void; usesRoot?: boolean }
type Formula = { calculation: Calculation; publish: (value: Evaluation) => void }
type Subscription = (Display | Formula) & {
  dependencies?: Map<string, string>
}

/** Visible references, calculations and previews share a single worker and source budget. */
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
      if ('node' in item && item.usesRoot) {
        // Keep an open local outline mounted while updating its headings.
        if (item.node.ref.kind !== 'index') item.publish(undefined)
        this.enqueue(item)
      }
    }
  }

  subscribe(element: Element | null, node: AnyReferenceNode, immediate: boolean, publish: Display['publish']) {
    // The provider owns the worker. A keyed preview can briefly have no
    // subscribers, e.g. during IME composition or a numeric field edit.
    const subscription = { node, publish }
    if (!element || immediate || typeof IntersectionObserver === 'undefined') {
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
      if (element) {
        this.observer?.unobserve(element)
        this.waiting.delete(element)
      }
      this.unsubscribe(subscription)
    }
  }

  calculate({ draft, ...trial }: Calculation, publish: Formula['publish']) {
    // A new region exists only in the temporary draft. Never replace the
    // worker's shared root with it, or resend an identical saved document.
    const calculation = draft && draft !== this.root.body ? { ...trial, draft } : trial
    const item = { calculation, publish }
    this.enqueue(item)
    return () => this.unsubscribe(item)
  }

  private unsubscribe(item: Subscription) {
    this.listeners.delete(item)
    this.queued.delete(item)
  }

  private observe(key: string, version?: string) {
    this.pending?.record(key, version)
    for (const item of this.listeners) {
      const revoked = !version && 'node' in item && item.node.ref.document === key && this.queued.has(item)
      if (revoked || (item.dependencies?.has(key) && item.dependencies.get(key) !== version)) this.invalidate(item)
    }
    if (!this.pending && this.cached.has(key) && this.cached.get(key) !== version) this.dropWorker()
  }

  private invalidate(item: Subscription, failure: Outcome = unavailable) {
    item.dependencies = undefined
    this.queued.delete(item)
    if ('node' in item) {
      item.usesRoot = false
      item.publish(failure)
    } else item.publish({ failed: true })
  }

  private enqueue(subscription: Subscription) {
    this.stopWatching ??= watchSources((key, version) => this.observe(key, version))
    this.listeners.add(subscription)
    this.queued.add(subscription)
    if (!this.pending && this.timer === undefined) this.timer = window.setTimeout(() => this.flush(), 32)
  }

  private flush() {
    this.timer = undefined
    if (!this.queued.size) return
    // A calculation has one optional override and its own set of inputs. Serialize
    // sessions so a check always covers a consistent snapshot of the shared cache.
    const [first] = this.queued
    const calculation = 'calculation' in first ? first.calculation : undefined
    const batch = calculation ? [first] : [...this.queued].filter(item => 'node' in item)
    const refs = new Map<string, AnyReferenceNode>()
    for (const item of batch) {
      this.queued.delete(item)
      // The editor and the formula picker can subscribe to the same insertion.
      if ('node' in item) refs.set(item.node.key, item.node)
    }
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
          const keys = 'node' in item ? data.dependencies[item.node.key] : Object.keys(data.versions)
          if (keys.some(key => changes.rejects(key, data.versions[key]))) {
            this.invalidate(item)
            continue
          }
          item.dependencies = new Map(keys.map(key => [key, data.versions[key]]))
          if ('calculation' in item) {
            // The hook subscribes again for each draft and each trial expression.
            if (snapshot === this.root) item.publish(data.evaluation ?? { failed: true })
            continue
          }
          const result = data.results[item.node.key]
          item.usesRoot = result?.usesRoot
          if (item.usesRoot && snapshot !== this.root) this.queued.add(item)
          else item.publish(result ?? 'failed')
        }
        this.flush()
      }
      worker.onerror = worker.onmessageerror = () => this.fail(0, batch)
      this.timer = window.setTimeout(() => this.fail(0, batch), 30_000)
      worker.postMessage({ root, refs: [...refs.values()], calculation } satisfies ReferenceRequest)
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
    for (const item of this.listeners) this.invalidate(item, failure)
    for (const item of this.waiting.values()) this.invalidate(item, failure)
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
