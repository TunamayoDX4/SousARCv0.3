import { ReaderHttpError, readLimited } from './http.ts'

export { readLimited }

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

export async function readLocalJson<T>(response: Response): Promise<T> {
  expectJson(response)
  const bytes = await readLimited(response, 32 * 1024)
  return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes)) as T
}
