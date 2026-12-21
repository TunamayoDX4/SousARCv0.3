import { ReaderHttpError } from '../reader/api.ts'
import { readLimited } from '../reader/bookSearchHttp.ts'
import type { EditableBody } from '../reader/types.ts'
import type { ReferenceSource, ReferenceStep } from './types.ts'

const path = '/api/v1/reference-sources'
const maxDocuments = 32
const maxBytes = 16 * 1024 * 1024
const text = new TextEncoder()

async function query(keys: string[], signal: AbortSignal, check?: Record<string, string>): Promise<ReferenceSource[]> {
  signal.throwIfAborted()
  const response = await fetch(path, {
    method: 'QUERY', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
    headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify({ keys, check }), signal,
  })
  signal.throwIfAborted()
  if (response.status !== 200) {
    void response.body?.cancel().catch(() => {})
    throw new ReaderHttpError(response.status)
  }
  if (response.headers.get('Content-Type')?.split(';', 1)[0].trim() !== 'application/json') {
    throw new Error('Expected reference JSON')
  }
  // Leave room for the envelope, titles and opaque version tokens.
  const bytes = await readLimited(response, maxBytes + 1024 * 1024)
  signal.throwIfAborted()
  const { sources } = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  const expected = new Set(keys)
  if (!Array.isArray(sources) || sources.length !== expected.size) throw new Error('Incomplete source response')
  for (const source of sources) {
    if (!expected.delete(source.key) || 'limited' in source || (Object.keys(source).length !== 1 &&
      (!source.version || typeof source.version !== 'string' || typeof source.title !== 'string' ||
        !(source.body === null || source.body?.['doc-root']?.type === 'section')))) {
      throw new Error('Unexpected source')
    }
  }
  return sources
}

/** One immutable root and one worker. A failed check invalidates the whole set. */
export class ReferenceSources {
  private readonly saved = new Map<string, ReferenceSource>()
  private bytes = 0

  async read(keys: string[], signal: AbortSignal) {
    const unique = [...new Set(keys)]
    if (unique.length > maxDocuments) throw new RangeError('Too many sources')
    // Lazy batches share a single budget. A late excess must not erase
    // already visible content or break a local table of contents.
    const missing = unique.filter(key => !this.saved.has(key)).slice(0, maxDocuments - this.saved.size)
    if (missing.length) {
      let fetched: ReferenceSource[]
      try {
        fetched = await query(missing, signal)
      } catch (error) {
        if (!(error instanceof ReaderHttpError && error.status === 413)) throw error
        // Do not retry the oversized batch as many costly single requests.
        fetched = missing.map(key => ({ key, limited: true }))
      }
      for (const source of fetched) {
        const size = (source.version ? text.encode(JSON.stringify(source.title)).length : 0)
          + (source.body ? text.encode(JSON.stringify(source.body)).length : 0)
        if (this.bytes + size > maxBytes) {
          this.saved.set(source.key, { key: source.key, limited: true })
        } else {
          this.bytes += size
          this.saved.set(source.key, source)
        }
      }
    }
    return keys.map((key): ReferenceSource => this.saved.get(key) ?? { key, limited: true })
  }

  async check(signal: AbortSignal) {
    const versions: Record<string, string> = {}
    for (const source of this.saved.values()) {
      if (source.version) versions[source.key] = source.version
    }
    if (Object.keys(versions).length) await query([], signal, versions)
    signal.throwIfAborted()
  }

  async resolve(session: { step(sources: ReferenceSource[]): ReferenceStep; free(): void }, signal: AbortSignal) {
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
        step = session.step(sources)
      }
      if (supplied.size) await this.check(signal)
      return step.results
    } finally {
      session.free()
    }
  }
}

export async function readReferenceSource(key: string, signal: AbortSignal): Promise<EditableBody | null> {
  try {
    const sources = new ReferenceSources()
    const [source] = await sources.read([key], signal)
    if (source.limited) throw new RangeError('参照の展開上限を超えました')
    if (!source.version) throw new Error('参照先を利用できません')
    await sources.check(signal)
    signal.throwIfAborted()
    return source.body
  } catch (error) {
    if (!signal.aborted && error instanceof ReaderHttpError && error.status === 401) {
      globalThis.window?.dispatchEvent(new Event('sousarc-session-expired'))
    }
    throw error
  }
}
