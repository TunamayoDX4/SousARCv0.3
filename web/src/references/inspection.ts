import { ReaderHttpError, readLimited } from '../reader/http.ts'
import type { Reference, ReferenceIssue, ReferenceTarget } from './types.ts'
import type { DocumentHeader, Entry } from '../reader/types.ts'

type Location = { document: string; title: string; revision: string; anchor: string }
type Listing<Item> = {
  version: string
  offset: number
  limit: number
  total: number
  documents: number
  items: Item[]
}

export type UsageItem = Location & { key: string; document_total: number; formula?: boolean } & (
  | { kind: 'import'; export_id: string }
  | { kind: 'retrieve'; target_kind: ReferenceTarget['kind']; target_key: string }
)
export type UsagePage = Listing<UsageItem> & {
  document: string
  imports: number
  retrieves: number
  exports: { export_id: string; documents: number; total: number }[]
}
export type HealthItem = Location & {
  key: string
  kind: Reference['kind'] | 'formula' | 'link'
  category: 'broken' | 'formula' | 'empty' | 'unchecked'
  issue: ReferenceIssue | 'invalid_link'
  message: string
  source?: Location & { cell: string }
}
export type InspectionLocation = Location & { key: string; kind: HealthItem['kind'] }
export type OpenInspection = (entry: Entry, location: InspectionLocation, edit: boolean) => void

export function sameInspectionLocation(left: InspectionLocation, right: InspectionLocation) {
  return left.document === right.document && left.revision === right.revision &&
    left.anchor === right.anchor && left.key === right.key && left.kind === right.kind
}

export function usageLocation(item: UsageItem): InspectionLocation {
  return item.formula ? { ...item, kind: 'formula' } : item
}

export function formulaLocation(item: HealthItem): InspectionLocation | undefined {
  if (!item.source) return
  const { cell, ...location } = item.source
  return { ...location, key: cell, kind: 'formula' }
}

export type HealthPage = Listing<HealthItem> & { book: string; unchecked: number }

// The header is obtained before rechecking the inspected page so that
// navigation cannot use a header from a now-obsolete list.
export async function confirmInspectionLocation(location: InspectionLocation, edit: boolean,
  header: () => Promise<DocumentHeader>, recheck: () => Promise<UsagePage | HealthPage>, signal: AbortSignal) {
  signal.throwIfAborted()
  const info = await header()
  signal.throwIfAborted()
  if (info.entry.key !== location.document || (edit && !info.can_update_document)) throw new ReaderHttpError(403)
  const fresh = await recheck()
  const found = fresh.items.some(item => sameInspectionLocation('category' in item ? item : usageLocation(item), location)
    || ('category' in item && !!item.source && sameInspectionLocation(formulaLocation(item)!, location)))
  if (!found) throw new ReaderHttpError(409)
  signal.throwIfAborted()
  return info.entry
}
type Window = { offset?: number; limit?: number; version?: string }
export type UsageQuery = Window & { document: string; export_id?: string; kind?: UsageItem['kind'] }
export type HealthQuery = Window & { book: string }

async function query<T extends UsagePage | HealthPage>(name: 'usages' | 'health', request: UsageQuery | HealthQuery,
  signal: AbortSignal): Promise<T> {
  signal.throwIfAborted()
  const response = await fetch('/api/v1/reference-' + name, {
    method: 'QUERY', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
    headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify(request), signal,
  })
  signal.throwIfAborted()
  if (response.status !== 200) {
    if (response.status === 401) globalThis.window?.dispatchEvent(new Event('sousarc-session-expired'))
    void response.body?.cancel().catch(() => {})
    throw new ReaderHttpError(response.status)
  }
  if (response.headers.get('Content-Type')?.split(';', 1)[0].trim() !== 'application/json') {
    throw new Error('一覧の形式を確認できません。')
  }
  const bytes = await readLimited(response, 4 * 1024 * 1024)
  signal.throwIfAborted()
  const page: T = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  const matches = 'book' in request ? 'book' in page && page.book === request.book
    : 'document' in page && page.document === request.document
  if (!matches || !page.version || (request.version !== undefined && page.version !== request.version)
    || page.offset !== (request.offset ?? 0) || page.limit !== (request.limit ?? 50)
    || !Number.isSafeInteger(page.total) || page.total < 0 || !Array.isArray(page.items)
    || page.items.length > page.limit || (!page.items.length && page.offset < page.total)) {
    throw new Error('一覧の対象または版が変わりました。もう一度取得してください。')
  }
  return page
}

export function referenceUsages(request: UsageQuery, signal: AbortSignal) {
  return query<UsagePage>('usages', request, signal)
}
export function referenceHealth(request: HealthQuery, signal: AbortSignal) {
  return query<HealthPage>('health', request, signal)
}
