import { apiPath, publicPath } from '../publicPath.ts'
import { ReaderHttpError, readLimited } from '../reader/http.ts'
import type { BlockNode, EditableBody, FunctionRegion, InlineNode } from '../reader/types.ts'
import { reportSource, SourceChanges, watchSources } from './observations.ts'
import type { AnyReferenceNode, ReferenceSource, ReferenceStep } from './types.ts'

const maxDocuments = 32
const maxBytes = 16 * 1024 * 1024
const text = new TextEncoder()

async function query(path: string, keys: string[], signal: AbortSignal, budget: number,
  check?: Record<string, string>): Promise<ReferenceSource[]> {
  signal.throwIfAborted()
  const response = await fetch(path, {
    method: 'QUERY', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
    headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify(check ? { keys, check } : { keys, bytes: budget }), signal,
  })
  signal.throwIfAborted()
  if (response.status !== 200) {
    void response.body?.cancel().catch(() => {})
    throw new ReaderHttpError(response.status)
  }
  if (response.headers.get('Content-Type')?.split(';', 1)[0].trim() !== 'application/json') {
    throw new Error('Expected reference JSON')
  }
  // Titles and bodies count against the budget. The UUID, version and
  // delimiters have a separate allowance shared with the authority.
  const bytes = await readLimited(response, budget + 256 * maxDocuments)
  signal.throwIfAborted()
  const { sources } = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  const expected = new Set(keys)
  if (!Array.isArray(sources) || sources.length !== expected.size) throw new Error('Incomplete source response')
  for (const source of sources) {
    if (!source || !expected.delete(source.key)) throw new Error('Unexpected source')
    const fields = Object.keys(source).length
    if (fields === 1 || (fields === 2 && source.limited === true)) continue
    if (fields !== 4 || !source.version || typeof source.version !== 'string' || typeof source.title !== 'string' ||
        !(source.body === null || source.body?.['doc-root']?.type === 'section')) {
      throw new Error('Unexpected source')
    }
  }
  return sources
}

// Keep only the quota and outstanding version checks across worker loss.
// A replacement has no bodies and must fetch any content it needs again.
export type SourceUsage = { keys: Set<string>; bytes: number; versions: Map<string, string> }

type Session = { step(sources: ReferenceSource[]): ReferenceStep; free(): void }

export function resolveOutline(session: Session) {
  try {
    const result = session.step([])
    if (result.needed.length) throw new Error('A draft index requested external sources')
    return result
  } finally {
    session.free()
  }
}

/** All external projections and calculations in a provider share this budget. */
export class ReferenceSources {
  private readonly path: string
  private readonly saved = new Map<string, ReferenceSource>()
  private readonly deny: (keys: string[]) => void
  private readonly usage: SourceUsage
  private readonly onRead?: (usage: SourceUsage) => void

  constructor(deny: (keys: string[]) => void = keys => keys.forEach(key => reportSource(key)),
    usage: SourceUsage = { keys: new Set(), bytes: 0, versions: new Map() }, onRead?: (usage: SourceUsage) => void,
    prefix = publicPath) {
    this.path = apiPath('/reference-sources', prefix)
    this.deny = deny
    this.usage = usage
    this.onRead = onRead
  }

  private async request(keys: string[], signal: AbortSignal, check?: Record<string, string>) {
    try {
      const sources = await query(this.path, keys, signal, maxBytes - this.usage.bytes, check)
      const denied = sources.filter(source => !source.version && !source.limited).map(source => source.key)
      if (denied.length) this.deny(denied)
      return sources
    } catch (error) {
      if (!signal.aborted && error instanceof ReaderHttpError && [403, 404, 409].includes(error.status)) {
        // A failed batch check does not say which version was rejected.
        if (check) {
          this.saved.clear()
          this.usage.versions.clear()
        }
        this.deny(check ? Object.keys(check) : keys)
      }
      throw error
    }
  }

  async read(keys: string[], signal: AbortSignal) {
    const unique = [...new Set(keys)]
    if (unique.length > maxDocuments) throw new RangeError('Too many sources')
    // Lazy batches share a single budget. A late excess must not erase
    // already visible content or break a local table of contents.
    let remaining = maxDocuments - this.usage.keys.size
    const missing = unique.filter(key => {
      if (this.saved.has(key)) return false
      if (this.usage.keys.has(key)) return true
      if (!remaining) return false
      remaining--
      return true
    })
    if (missing.length) {
      let fetched: ReferenceSource[]
      try {
        fetched = await this.request(missing, signal)
      } catch (error) {
        if (!(error instanceof ReaderHttpError && error.status === 413)) throw error
        // Do not retry the oversized batch as many costly single requests.
        fetched = missing.map(key => ({ key, limited: true }))
      }
      for (const source of fetched) {
        this.usage.keys.add(source.key)
        const size = (source.version ? text.encode(JSON.stringify(source.title)).length : 0)
          + (source.body ? text.encode(JSON.stringify(source.body)).length : 0)
        if (this.usage.bytes + size > maxBytes) {
          this.saved.set(source.key, { key: source.key, limited: true })
        } else {
          this.usage.bytes += size
          const previous = this.usage.versions.get(source.key)
          if (source.version) {
            if (previous && previous !== source.version) this.deny([source.key])
            this.usage.versions.set(source.key, source.version)
          } else if (!source.limited) this.usage.versions.delete(source.key)
          this.saved.set(source.key, source)
        }
      }
      this.onRead?.(this.usage)
    }
    return keys.map((key): ReferenceSource => this.saved.get(key) ?? { key, limited: true })
  }

  async check(signal: AbortSignal) {
    if (this.usage.versions.size) await this.request([], signal, Object.fromEntries(this.usage.versions))
    signal.throwIfAborted()
  }

  async resolve(session: Session,
    signal: AbortSignal, versions: Record<string, string> = {}) {
    try {
      let step = session.step([])
      const supplied = new Set<string>()
      while (step.needed.length) {
        const keys = [...new Set(step.needed)]
        for (const key of keys) {
          if (supplied.has(key)) throw new Error('Repeated source request')
          supplied.add(key)
        }
        const sources = await this.read(keys, signal)
        signal.throwIfAborted()
        for (const source of sources) {
          if (source.version) versions[source.key] = source.version
        }
        step = session.step(sources)
      }
      if (supplied.size) await this.check(signal)
      return step
    } finally {
      session.free()
    }
  }

  // WASM requests a union of dependencies for the whole batch. Bound each
  // result to the reachable subset, conservatively including unselected
  // branches within a source, without resolving the selection a second time.
  dependencies(refs: AnyReferenceNode[], versions: Record<string, string>, root: { documentKey: string; body: EditableBody }) {
    const edges = new Map<string, Set<string>>()
    function outputs(region: FunctionRegion, keys: Set<string>) {
      for (const { formula } of region.outputs) if (formula.input) keys.add(formula.input.document)
    }
    function inlines(nodes: InlineNode<true>[], keys: Set<string>) {
      for (const node of nodes) {
        if (node.type === 'inline_reference') keys.add(node.ref.document)
        if (node.type === 'inline_function') outputs(node, keys)
      }
    }
    function scan(block: BlockNode<true>, keys: Set<string>) {
      if (block.type === 'block_reference') {
        if (block.ref.document) keys.add(block.ref.document)
      } else if (block.type === 'block_function') {
        outputs(block, keys)
      } else if (block.type === 'paragraph') {
        inlines(block.children, keys)
      } else if (block.type === 'table') {
        // A projected formula can read an ordinary cell outside the selected range.
        for (const row of block.body.rows) for (const cell of row.cols) {
          if (cell.type === 'table_cell') inlines(cell.children, keys)
          if (cell.type === 'function_cell' && cell.formula.input) keys.add(cell.formula.input.document)
        }
      } else if (block.type === 'list') {
        for (const item of block.children) for (const child of item.children) scan(child, keys)
      } else if ('children' in block) {
        for (const child of block.children) scan(child, keys)
      }
    }
    const dependencies: Record<string, string[]> = {}
    const count = Object.keys(versions).length
    for (const { key, ref } of refs) {
      const start = ref.document ?? root.documentKey
      const reachable = new Set([start])
      if (ref.kind !== 'index' && (count > 1 || start === root.documentKey)) {
        for (const id of reachable) {
          const body = id === root.documentKey ? root.body : this.saved.get(id)?.body
          if (!body) continue
          if (!edges.has(id)) {
            const keys = new Set<string>()
            scan(body['doc-root'], keys)
            edges.set(id, keys)
          }
          for (const child of edges.get(id)!) {
            if (child === root.documentKey || versions[child]) reachable.add(child)
          }
        }
      }
      dependencies[key] = [...reachable].filter(id => versions[id])
    }
    return dependencies
  }
}

export async function readReferenceSource(key: string, signal: AbortSignal, invalidate?: () => void): Promise<EditableBody | null> {
  signal.throwIfAborted()
  const changes = new SourceChanges()
  let version: string | undefined
  const stop = watchSources((id, next) => {
    if (id !== key || signal.aborted) return
    changes.record(key, next)
    if (!next || (version && version !== next)) invalidate?.()
  })
  try {
    const sources = new ReferenceSources()
    const [source] = await sources.read([key], signal)
    if (source.limited) throw new RangeError('参照の展開上限を超えました')
    if (!source.version) throw new Error('参照先を利用できません')
    await sources.check(signal)
    signal.throwIfAborted()
    if (changes.rejects(key, source.version)) throw new Error('参照先を利用できません')
    version = source.version
    reportSource(key, version)
    return source.body
  } catch (error) {
    if (!signal.aborted && error instanceof ReaderHttpError && error.status === 401) {
      globalThis.window?.dispatchEvent(new Event('sousarc-session-expired'))
    }
    throw error
  } finally {
    if (version && invalidate && !signal.aborted) signal.addEventListener('abort', stop, { once: true })
    else stop()
  }
}
