import { apiPath } from '../publicPath.ts'
import { ReaderHttpError, readLimited } from './http.ts'
import { selectedBranches } from './treeSelection.ts'
import type { Entry } from './types.ts'

export const maxDocuments = 256
export type Resolution = 'resolved' | 'source'
type Selection = { root: string; keys?: never } | { keys: string[]; root?: never }
type ExportRequest = Selection & { resolution: Resolution; strict: boolean }
export type Diagnostic = { key: string; node_handle: string; issue: string }
type ExportResult = { file: Blob; count: number; diagnostics: number } | { diagnostics: Diagnostic[] }

export function exportSelection(order: Entry[], selection: Selection) {
  const byKey = new Map(order.map(entry => [entry.key, entry]))
  if (selection.keys) {
    const { keys } = selection
    if (new Set(keys).size !== keys.length || keys.some(key => !byKey.has(key))) return []
    return keys.map(key => byKey.get(key)!)
  }
  const root = byKey.get(selection.root)
  if (!root || root.kind === 'tag') return []
  const { effective } = selectedBranches(order, { explicit: new Set([root.key]), anchor: null })
  return order.filter(entry => entry.kind !== 'tag' && effective.has(entry.key))
}

export function moveDocument(keys: string[], index: number, step: -1 | 1) {
  const to = index + step
  if (index < 0 || index >= keys.length || to < 0 || to >= keys.length) return keys
  const next = keys.slice()
  next.splice(to, 0, ...next.splice(index, 1))
  return next
}

export function exportFilename(title: string) {
  const safe = [...title].slice(0, 48).join('').replace(/[^\p{L}\p{N}-]/gu, '_')
  return 'Markdown-' + (safe || 'documents') + '.zip'
}

export function exportProblem(error: unknown) {
  const messages: Record<number, string> = {
    400: '出力対象を選び直してください。',
    401: 'ログインし直してください。',
    403: '一括出力が無効か、閲覧権限がありません。',
    404: '対象の文書を開けません。文書一覧と閲覧権限を確認してください。',
    409: '文書が更新されました。一括出力を開き直してください。',
    413: '文書数またはデータ量が上限を超えました。出力対象を減らしてください。',
    422: '文書を解決できませんでした。参照や式を確認してください。',
    429: '一括出力が混み合っています。少し待ってから再試行してください。',
    504: '一括出力が時間切れになりました。出力対象を減らして再試行してください。',
  }
  if (error instanceof RangeError) return messages[413]
  return (error instanceof ReaderHttpError && messages[error.status]) || '一括出力に失敗しました。接続を確認して再試行してください。'
}

function isDiagnostic(value: unknown): value is Diagnostic {
  return !!value && typeof value === 'object' && 'key' in value && typeof value.key === 'string'
    && 'node_handle' in value && typeof value.node_handle === 'string' && 'issue' in value && typeof value.issue === 'string'
}

// output.rs writes an un-commented ZIP with a manifest and one or two files per document.
// Read the actual entry count from the end record in case the tree changed since opening.
function documentCount(bytes: Uint8Array, resolution: Resolution) {
  if (bytes.length < 22) throw new Error('Incomplete ZIP')
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  const end = bytes.length - 22
  const count = (view.getUint16(end + 10, true) - 1) / (resolution === 'source' ? 2 : 1)
  if (view.getUint32(0, true) !== 0x04034b50 || view.getUint32(end, true) !== 0x06054b50
    || !Number.isInteger(count) || count < 1 || count > maxDocuments) throw new Error('Invalid document ZIP')
  return count
}

export async function exportDocuments(request: ExportRequest, signal: AbortSignal): Promise<ExportResult> {
  signal.throwIfAborted()
  const response = await fetch(apiPath('/document-exports'), {
    method: 'QUERY', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
    headers: { Accept: 'application/zip, application/json', 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify(request), signal,
  })
  signal.throwIfAborted()
  const type = response.headers.get('Content-Type')?.split(';', 1)[0].trim()
  if (response.status === 422 && type === 'application/json') {
    const bytes = await readLimited(response, 1024 * 1024)
    signal.throwIfAborted()
    const result = JSON.parse(new TextDecoder().decode(bytes))
    if (result?.error === 'unresolved' && Array.isArray(result.diagnostics) && result.diagnostics.length
      && result.diagnostics.every(isDiagnostic)) return { diagnostics: result.diagnostics }
    throw new ReaderHttpError(422)
  }
  if (response.status !== 200 || type !== 'application/zip') {
    if (response.status === 401) globalThis.window?.dispatchEvent(new Event('sousarc-session-expired'))
    void response.body?.cancel().catch(() => {})
    throw new ReaderHttpError(response.status)
  }
  const header = response.headers.get('X-SousARC-Diagnostics')
  if (!header || !/^\d+$/.test(header) || !Number.isSafeInteger(Number(header))) throw new Error('Invalid diagnostic count')
  const bytes = await readLimited(response, 32 * 1024 * 1024)
  signal.throwIfAborted()
  const count = documentCount(bytes, request.resolution)
  return { file: new Blob([bytes], { type }), count, diagnostics: Number(header) }
}
