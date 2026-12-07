import { AuthInputError } from './api.ts'

export const externalApiOperations = {
  search: { label: '検索', method: 'QUERY', path: '/search' },
  searchOptions: { label: '検索の対応メソッドと本文形式', method: 'OPTIONS', path: '/search' },
  resolve: { label: '文書URL・キーの解決', method: 'POST', path: '/handles' },
  handle: { label: 'ハンドル詳細の取得', method: 'GET', path: '/handles/{h}' },
  metadata: { label: '文書のメタデータ', method: 'GET', path: '/documents/{h}/metadata' },
  relations: { label: '周辺関係の取得', method: 'GET', path: '/documents/{h}/relations' },
  nodes: { label: 'ノード一覧・見出し検索', method: 'GET', path: '/documents/{h}/nodes' },
  node: { label: 'ノードの取得', method: 'GET', path: '/documents/{h}/nodes/{n}' },
  section: { label: '見出しで節を取得', method: 'GET', path: '/documents/{h}/section' },
  ssdf: { label: '文書の SSDF', method: 'GET', path: '/documents/{h}/ssdf' },
  locatorSsdf: { label: '文書URL・UUIDで SSDF を取得', method: 'GET', path: '/ssdf' },
  export: { label: 'エクスポート', method: 'GET', path: '/documents/{h}/export' },
  create: { label: 'Page を作成', method: 'POST', path: '/pages' },
  update: { label: '文書を更新', method: 'PATCH', path: '/documents/{h}' },
  reserve: { label: 'ノード仮IDの予約', method: 'POST', path: '/documents/{h}/node-reservations' },
  edit: { label: 'ノード編集', method: 'PATCH', path: '/documents/{h}/nodes' },
} as const

export const externalApiRelations = {
  hierarchy: '祖先と子孫',
  siblings: 'きょうだい',
  tags: '付与されたタグ',
  tag_members: 'このタグが付与された文書',
  shared_tags: 'タグを共有する文書',
  outgoing_links: 'リンク先',
  incoming_links: 'リンク元',
} as const

export type ExternalApiOperation = keyof typeof externalApiOperations

type RequestFields = {
  handle: string; node: string; heading: string; format: string; part: string
  occurrence?: string; relation?: string; hops?: string; include?: string[]; limit?: string; cursor?: string
  locator?: { mode: 'url' | 'key'; value: string; kind?: string; workshopKey?: string; bookKey?: string }
}

function segment(value: string, label: string) {
  const key = value.trim()
  if (!key || key === '.' || key === '..') throw new AuthInputError(`${label}を入力してください。`)
  return encodeURIComponent(key)
}

export function externalApiRequest(operation: ExternalApiOperation, fields: RequestFields) {
  const { method, path: template } = externalApiOperations[operation]
  const path = '/api/v1/external' + template
    .replace('{h}', () => segment(fields.handle, '文書ハンドル'))
    .replace('{n}', () => segment(fields.node, 'ノードキー'))
  const query = new URLSearchParams()
  if (operation === 'handle' || operation === 'relations') {
    if (operation === 'relations') {
      query.set('relation', fields.relation ?? 'hierarchy')
      if (fields.hops?.trim()) query.set('hops', fields.hops.trim())
      if (fields.limit?.trim()) query.set('limit', fields.limit.trim())
      if (fields.cursor?.trim()) query.set('cursor', fields.cursor.trim())
    }
    if (fields.include?.length) query.set('include', fields.include.join(','))
  }
  if (operation === 'locatorSsdf') {
    const locator = fields.locator
    const value = locator?.value.trim()
    if (!locator || !value) throw new AuthInputError('文書URLまたはUUIDを入力してください。')
    query.set(locator.mode, value)
    if (locator.mode === 'key') {
      if (locator.kind) query.set('kind', locator.kind)
      if (locator.workshopKey?.trim()) query.set('workshop_key', locator.workshopKey.trim())
      if (locator.bookKey?.trim()) query.set('book_key', locator.bookKey.trim())
    }
  }
  if (operation === 'nodes' && fields.heading.trim()) query.set('heading', fields.heading.trim())
  if (operation === 'section') {
    if (!fields.heading.trim()) throw new AuthInputError('見出しを入力してください。')
    query.set('heading', fields.heading)
    if (fields.occurrence?.trim()) query.set('occurrence', fields.occurrence.trim())
  }
  if (operation === 'export') {
    query.set('format', fields.format)
    query.set('part', fields.part)
    if (fields.part === 'node') {
      if (!fields.node.trim()) throw new AuthInputError('ノードキーを入力してください。')
      query.set('node', fields.node.trim())
    }
  }
  return { method, path: query.size ? path + '?' + query : path }
}

function parseJson(source: string): unknown {
  try { return JSON.parse(source) } catch { return undefined }
}

function isObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

export async function verifyExternalApi(request: ReturnType<typeof externalApiRequest>, bearer: string, source: string, signal: AbortSignal) {
  const token = bearer.trim()
  if (request.method !== 'OPTIONS' && (!token || /\s/.test(token))) throw new AuthInputError('Bearer トークンを入力してください。')
  const headers: Record<string, string> = request.method === 'OPTIONS' ? {} : { Authorization: 'Bearer ' + token }
  const options: RequestInit = {
    method: request.method, headers, credentials: 'omit', cache: 'no-store', redirect: 'manual', signal,
  }
  if (request.method !== 'GET' && request.method !== 'OPTIONS') {
    if (!isObject(parseJson(source))) throw new AuthInputError('リクエスト本文に JSON オブジェクトを入力してください。')
    options.headers = { ...headers, 'Content-Type': 'application/json' }
    options.body = source
  }
  const response = await fetch(request.path, options)
  if (request.method === 'OPTIONS' && response.ok) {
    const body = ['Allow', 'Accept-Query'].map(name => name + ': ' + (response.headers.get(name) ?? '—')).join('\n')
    return { status: response.status, body, data: undefined }
  }
  const contentType = response.headers.get('content-type')?.split(';', 1)[0].trim()
  if (contentType === 'application/msgpack' || contentType === 'application/octet-stream') {
    const bytes = await response.arrayBuffer()
    return { status: response.status, body: `${contentType}（${bytes.byteLength} バイト）`, data: undefined }
  }
  const body = await response.text()
  const json = contentType === 'application/json' ? parseJson(body) : undefined
  const display = json === undefined ? body : JSON.stringify(json, null, 2)
  return { status: response.status, body: display.replaceAll(token, '…'), data: response.ok && isObject(json) ? json : undefined }
}
