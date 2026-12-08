import { ReaderHttpError } from './api.ts'

export const searchPath = '/api/v1/search'
export const jsonType = 'application/json'

export async function fetchSearch(path: string, { signal, body, accept = jsonType }: {
  signal?: AbortSignal
  body?: string
  accept?: string
} = {}) {
  const headers: Record<string, string> = { Accept: accept, 'X-SousARC-CSRF': '1' }
  if (body !== undefined) headers['Content-Type'] = jsonType
  const response = await fetch(path, {
    method: body === undefined ? 'GET' : 'QUERY',
    credentials: 'same-origin',
    // With no-referrer, Firefox sends Origin: null for a body-bearing request in same-origin mode.
    mode: body === undefined ? 'same-origin' : 'cors',
    redirect: 'error',
    cache: 'no-store',
    headers,
    signal,
    body,
  })
  signal?.throwIfAborted()
  if (!response.ok) {
    void response.body?.cancel().catch(() => {})
    throw new ReaderHttpError(response.status)
  }
  return response
}

export function expectJson(response: Response) {
  if (response.headers.get('Content-Type')?.split(';', 1)[0].trim() !== jsonType) {
    void response.body?.cancel().catch(() => {})
    throw new Error('Expected search JSON')
  }
}

export async function readLimited(response: Response, limit: number): Promise<Uint8Array> {
  if (Number(response.headers.get('Content-Length')) > limit) {
    void response.body?.cancel().catch(() => {})
    throw new RangeError('Search download exceeds the local byte limit')
  }
  if (!response.body) throw new Error('Missing search response body')
  const reader = response.body.getReader()
  const chunks: Uint8Array[] = []
  let size = 0
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      size += value.byteLength
      if (size > limit) throw new RangeError('Search download exceeds the local byte limit')
      chunks.push(value)
    }
  } catch (error) {
    void reader.cancel().catch(() => {})
    throw error
  } finally {
    reader.releaseLock()
  }
  const bytes = new Uint8Array(size)
  let offset = 0
  for (const chunk of chunks) {
    bytes.set(chunk, offset)
    offset += chunk.byteLength
  }
  return bytes
}

export async function readLocalJson<T>(response: Response): Promise<T> {
  expectJson(response)
  const bytes = await readLimited(response, 32 * 1024)
  return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes)) as T
}
