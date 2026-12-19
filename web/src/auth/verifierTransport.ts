import { AuthInputError } from './api.ts'

export function parseJson(source: string): unknown {
  try { return JSON.parse(source) } catch { return undefined }
}

export function isObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

export function jsonObject(source: string, message: string) {
  const value = parseJson(source)
  if (!isObject(value)) throw new AuthInputError(message)
  return value
}

export function bearerToken(bearer: string) {
  const token = bearer.trim()
  if (!token || /\s/.test(token)) throw new AuthInputError('Bearer トークンを入力してください。')
  return token
}

export function redactBearer(text: string, bearer: string) {
  const token = bearer.trim()
  if (!token) return text
  const representations = new Set([token, encodeURIComponent(token.replace(/[\uD800-\uDFFF]/gu, '\uFFFD')), JSON.stringify(token).slice(1, -1)])
  const escaped = [...representations].map(value => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
  // Match the full encoded value before its unencoded substrings.
  return text.replace(new RegExp(escaped.sort((a, b) => b.length - a.length).join('|'), 'g'), '…')
}

export type VerifierSession = { code: string; revision?: number }

export function readVerifierSession(value: unknown, bearer: string): VerifierSession | undefined {
  if (!isObject(value)) return undefined
  const { session_code: code, revision } = value
  if (typeof code !== 'string' || !code || redactBearer(code, bearer) !== code) return undefined
  if (typeof revision !== 'number' || !Number.isSafeInteger(revision) || revision < 0) return undefined
  return { code, revision }
}

export function verifierFetch(path: string, options: RequestInit) {
  return fetch(path, {
    ...options,
    mode: 'same-origin',
    // Firefox and WebKit can send Origin: null for a POST under the page's no-referrer policy.
    referrerPolicy: 'strict-origin',
    credentials: 'omit',
    cache: 'no-store',
    redirect: 'manual',
  })
}

export function responseContentType(response: Response) {
  return response.headers.get('content-type')?.split(';', 1)[0].trim().toLowerCase()
}

export function isImageType(type: unknown): type is string {
  return type === 'image/png' || type === 'image/jpeg' || type === 'image/gif' || type === 'image/webp'
}

export function responseStatus(status: number) {
  return status === 0 ? 'リダイレクト応答' : `HTTP ${status}`
}
