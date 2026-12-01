import type { DocumentBody, DocumentHeader, Entry, Hit, Tree, Workshop } from './types.ts'

export type ReaderPayload = {
  workshops: Workshop[]
  tree: Tree
  document: DocumentBody | null
  documentHeader: DocumentHeader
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
  tree: (key: string) => `/workshops/${encodeURIComponent(key)}/tree`,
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
