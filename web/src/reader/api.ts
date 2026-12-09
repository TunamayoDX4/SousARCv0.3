import type { CollectionField, CollectionResponse } from './collectionTypes.ts'
import type { DocumentBody, DocumentHeader, Entry, Hit, MovePageConflict, MovePageReceipt, Tree, TreeMove, Workshop } from './types.ts'

export type ReaderPayload = {
  workshops: Workshop[]
  tree: Tree
  document: DocumentBody | null
  documentHeader: DocumentHeader
  collection: CollectionResponse
  entries: Entry[]
  hits: Hit[]
}

type Kind = keyof ReaderPayload
type Decoder = (kind: string, bytes: Uint8Array) => Promise<unknown>

export class ReaderHttpError extends Error {
  readonly status: number
  constructor(status: number) {
    super(`HTTP ${status}`)
    this.status = status
  }
}

export const readerRoutes = {
  workshops: '/workshops',
  tree: (key: string) => `/workshops/${encodeURIComponent(key)}/tree?order_versions=true`,
  reorder: (key: string) => `/workshops/${encodeURIComponent(key)}/tree/reorder`,
  movePage: (key: string) => `/workshops/${encodeURIComponent(key)}/tree/move-page`,
  moveEntries: (key: string) => `/workshops/${encodeURIComponent(key)}/tree/move-entries`,
  collection(key: string, fields: readonly CollectionField[]) {
    const include = (['overview', 'snippet'] as const).filter(field => fields.includes(field))
    const query = include.length ? `?include=${include.join(',')}` : ''
    return `/documents/${encodeURIComponent(key)}/collection${query}`
  },
  document: (key: string) => `/documents/${encodeURIComponent(key)}`,
  documentHeader: (key: string) => `/document-header?key=${encodeURIComponent(key)}`,
  resolveAddress: (path: string) => `/document-header?path=${encodeURIComponent(path)}`,
  entries: (key: string) => `/tags/${encodeURIComponent(key)}/documents`,
  hits(query: string, workshop: string | null) {
    const params = new URLSearchParams({ q: query })
    if (workshop !== null) params.set('workshop', workshop)
    return `/search?${params}`
  },
}

export function createReaderApi(decode: Decoder, fetcher = fetch) {
  return async function get<K extends Kind>(kind: K, path: string, signal: AbortSignal): Promise<ReaderPayload[K]> {
    const response = await fetcher('/api/v1' + path, {
      credentials: 'same-origin',
      cache: 'no-store',
      headers: { Accept: 'application/msgpack' },
      signal,
    })
    signal.throwIfAborted()
    if (response.status === 401 && typeof window !== 'undefined') {
      window.dispatchEvent(new Event('sousarc-session-expired'))
    }
    if (kind === 'document' && response.status === 204) return null as ReaderPayload[K]
    if (response.status !== 200) {
      throw new ReaderHttpError(response.status)
    }
    const contentType = response.headers.get('content-type')?.split(';', 1)[0].trim()
    if (contentType !== 'application/msgpack') throw new Error('Expected MessagePack')
    const bytes = new Uint8Array(await response.arrayBuffer())
    signal.throwIfAborted()
    const dto = await decode(kind, bytes)
    signal.throwIfAborted()
    return dto as ReaderPayload[K]
  }
}

export class PageIdConflict extends ReaderHttpError {
  readonly conflicts: MovePageConflict['conflicts']
  constructor(detail: MovePageConflict) {
    super(409)
    this.conflicts = detail.conflicts
  }
}

export async function moveTreeEntry(workshop: string, input: TreeMove): Promise<MovePageReceipt | null> {
  const { encodeWrite, decode } = await import('../wasm.ts')
  const kind = 'entries' in input ? 'moveEntries' : 'destination_parent_key' in input ? 'movePage' : 'reorder'
  const body = new Uint8Array(await encodeWrite(kind, input))
  const route = readerRoutes[kind](workshop)
  const response = await fetch('/api/v1' + route, {
    method: 'POST',
    credentials: 'same-origin',
    cache: 'no-store',
    headers: { Accept: 'application/msgpack', 'Content-Type': 'application/msgpack', 'X-SousARC-CSRF': '1' },
    body,
  })
  if (response.status === 401) window.dispatchEvent(new Event('sousarc-session-expired'))
  if (kind === 'reorder' && response.status === 204) return null
  if (kind !== 'reorder' && response.headers.get('content-type')?.split(';', 1)[0].trim() === 'application/msgpack') {
    if (response.status === 200) {
      return await decode('movePageReceipt', new Uint8Array(await response.arrayBuffer())) as MovePageReceipt
    }
    if (response.status === 409) {
      const bytes = new Uint8Array(await response.arrayBuffer())
      if (bytes.length) throw new PageIdConflict(await decode('movePageConflict', bytes) as MovePageConflict)
    }
  }
  throw new ReaderHttpError(response.status)
}
