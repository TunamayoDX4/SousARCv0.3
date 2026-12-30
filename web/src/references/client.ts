import type { Evaluation } from '../functions/values.ts'
import { publicPath } from '../publicPath.ts'
import type { DocumentBody, EditableBody } from '../reader/types.ts'
import { reportSource, SourceChanges, watchSources } from './observations.ts'
import type { Calculation, ReferenceReply, ReferenceRequest } from './reference.worker.ts'
import type { SourceUsage } from './sources.ts'
import { blockDepths, localIndex, nextBatch } from './subscriptions.ts'
import type { AnyReferenceNode, ReferenceResult } from './types.ts'

export type Outcome = ReferenceResult | 'failed' | undefined
const unavailable: ReferenceResult = { blocks: [], issue: 'unavailable' }
type Display = { node: AnyReferenceNode; publish: (value: Outcome) => void; usesRoot?: boolean }
type Formula = { calculation: Calculation; publish: (value: Evaluation) => void }
type Subscription = (Display | Formula) & { dependencies?: Map<string, string> }

class Queue {
  readonly queued = new Set<Subscription>()
  worker?: Worker
  changed = true
  timer?: number
  pending?: SourceChanges

  finish() {
    window.clearTimeout(this.timer)
    this.timer = undefined
    this.pending = undefined
    // A settled worker must not retain callbacks, draft snapshots or trial expressions.
    if (this.worker) this.worker.onmessage = this.worker.onmessageerror = this.worker.onerror = null
  }

  dropWorker() {
    if (this.worker) {
      this.worker.terminate()
      this.worker = undefined
    }
    this.changed = true
  }

  dispose() {
    this.finish()
    this.queued.clear()
    this.dropWorker()
  }
}

/** Draft outlines never wait for the shared external display/calculation cache. */
export class ReferenceClient {
  private observer?: IntersectionObserver
  private readonly waiting = new Map<Element, Display>()
  private readonly listeners = new Set<Subscription>()
  private readonly outlines = new Queue()
  private readonly external = new Queue()
  private serial = 0
  private expired = false
  private stopWatching?: () => void
  private usage?: SourceUsage
  private root: Required<ReferenceRequest>['root']
  private depths?: Map<string, number>

  constructor(documentKey: string, body: DocumentBody<boolean>) {
    // v11 is decoded with all keys, as are editable snapshots used for previews.
    this.root = { documentKey, body: body as EditableBody }
  }

  private queue(item: Subscription) {
    return 'node' in item && localIndex(item.node, this.root.documentKey) ? this.outlines : this.external
  }

  updateDraft(body: DocumentBody<boolean>) {
    if (this.root.body === body) return
    const previous = this.root
    let before = this.depths
    this.depths = undefined
    this.root = { ...this.root, body: body as EditableBody }
    this.outlines.changed = this.external.changed = true
    for (const item of this.listeners) {
      if (!('node' in item)) continue
      const { node } = item
      if (!localIndex(node, this.root.documentKey) && !item.usesRoot) {
        if (node.type !== 'block_reference' || node.ref.kind === 'index') continue
        before ??= blockDepths(previous.body)
        this.depths ??= blockDepths(this.root.body)
        if (before.get(node.key) === this.depths.get(node.key)) continue
      }
      // Keep an open local outline mounted while updating its headings.
      if (node.ref.kind !== 'index') item.publish(undefined)
      this.enqueue(item)
    }
  }

  subscribe(element: Element | null, node: AnyReferenceNode, immediate: boolean, publish: Display['publish']) {
    if (this.expired) return () => {}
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
      if (element && this.waiting.get(element) === subscription) {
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
    this.queue(item).queued.delete(item)
  }

  private observe(key: string, version?: string) {
    const queue = this.external
    queue.pending?.record(key, version)
    for (const item of this.listeners) {
      if (this.queue(item) !== queue) continue
      const revoked = !version && 'node' in item && item.node.ref.document === key && queue.queued.has(item)
      if (revoked || (item.dependencies?.has(key) && item.dependencies.get(key) !== version)) this.invalidate(item)
    }
    if (!queue.pending && this.usage?.versions.has(key) && this.usage.versions.get(key) !== version) {
      this.usage.versions.delete(key)
      queue.dropWorker()
    }
  }

  private invalidate(item: Subscription, failure: Outcome = unavailable) {
    this.unsubscribe(item)
    if ('node' in item) item.publish(failure)
    else item.publish({ failed: true })
  }

  private enqueue(subscription: Subscription) {
    if (this.expired) return
    const queue = this.queue(subscription)
    if (queue === this.external) this.stopWatching ??= watchSources((key, version) => this.observe(key, version))
    this.listeners.add(subscription)
    queue.queued.add(subscription)
    if (!queue.pending && queue.timer === undefined) queue.timer = window.setTimeout(() => this.flush(queue), 32)
  }

  private flush(queue: Queue) {
    if (queue.pending) return
    window.clearTimeout(queue.timer)
    queue.timer = undefined
    if (!queue.queued.size) return
    const { batch, refs, calculation } = nextBatch(queue.queued)
    for (const item of batch) queue.queued.delete(item)
    const changes = queue.pending = new SourceChanges()
    const id = ++this.serial
    const snapshot = this.root
    const outline = queue === this.outlines
    const finish = () => {
      queue.finish()
      if (!outline && this.usage) {
        for (const [key, version] of this.usage.versions) {
          if (changes.rejects(key, version)) {
            this.usage.versions.delete(key)
            queue.dropWorker()
          }
        }
      }
    }
    const fail = (status: number) => {
      if (queue.pending !== changes) return
      if (status === 401) return this.expire()
      finish()
      if (!status) queue.dropWorker()
      const failure: Outcome = [403, 404, 409].includes(status) ? unavailable
        : status === 413 ? { blocks: [], issue: 'limit' } : 'failed'
      for (const item of batch) {
        if (!this.listeners.has(item) || (outline && snapshot !== this.root)) continue
        // Moving a block already queued a check for a new position. A
        // transport failure at the old one cannot cancel that check.
        if (failure === 'failed' && queue.queued.has(item)) continue
        // A draft outline can recover on the next edit. External failures
        // stay blocked until the provider or the subscription is replaced.
        if (outline && 'node' in item) item.publish(failure)
        else this.invalidate(item, failure)
      }
      this.flush(queue)
    }
    try {
      const root = queue.changed ? snapshot : undefined
      const usage = !outline && !queue.worker ? this.usage : undefined
      queue.changed = false
      const worker = queue.worker ??= new Worker(new URL('./reference.worker.ts', import.meta.url), { type: 'module' })
      worker.onmessage = ({ data }: MessageEvent<ReferenceReply>) => {
        if (queue.pending !== changes || data.id !== id) return
        if ('usage' in data) { this.usage = data.usage; return }
        if ('denied' in data) return data.denied.forEach(key => reportSource(key))
        if ('status' in data) return fail(data.status)
        for (const [key, version] of Object.entries(data.versions)) {
          if (!changes.rejects(key, version)) reportSource(key, version)
        }
        finish()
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
          if (item.usesRoot && snapshot !== this.root) queue.queued.add(item)
          if (!queue.queued.has(item)) item.publish(result ?? 'failed')
        }
        this.flush(queue)
      }
      worker.onerror = worker.onmessageerror = () => fail(0)
      queue.timer = window.setTimeout(() => fail(0), 30_000)
      worker.postMessage({ id, publicPath, outline, root, refs, calculation, usage } satisfies ReferenceRequest)
    } catch {
      fail(0)
    }
  }

  private expire() {
    this.expired = true
    for (const item of this.listeners) this.invalidate(item)
    for (const item of this.waiting.values()) this.invalidate(item)
    this.dispose()
    window.dispatchEvent(new Event('sousarc-session-expired'))
  }

  dispose() {
    this.observer?.disconnect()
    this.observer = undefined
    this.waiting.clear()
    this.stopWatching?.()
    this.stopWatching = undefined
    this.listeners.clear()
    this.outlines.dispose()
    this.external.dispose()
    this.usage = undefined
  }
}
