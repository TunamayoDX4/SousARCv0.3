import { AuthInputError } from './api.ts'
import { bearerToken, isObject, jsonObject, parseJson, redactBearer, responseContentType, verifierFetch } from './verifierTransport.ts'

export const externalApiRelations = {
  hierarchy: '祖先と子孫',
  siblings: 'きょうだい',
  tags: '付与されたタグ',
  tag_members: 'このタグが付与された文書',
  shared_tags: 'タグを共有する文書',
  outgoing_links: 'リンク先',
  incoming_links: 'リンク元',
} as const

export type DocumentContext = { handle: string; revision?: string; tempId?: string }
export type FieldValues = Readonly<Record<string, string | readonly string[] | undefined>>
type Field = {
  name: string
  label: string
  pathSegment?: string
  query?: boolean
  required?: boolean
  preserveWhitespace?: boolean
  remember?: boolean
  when?: { field: string; value: string }
} & (
  | { kind?: 'text'; placeholder?: string }
  | { kind: 'number'; placeholder?: string; min: number; max?: number }
  | { kind: 'select' | 'checkboxes'; choices: Readonly<Record<string, string>> }
)

type Definition = {
  label: string
  method: 'GET' | 'HEAD' | 'OPTIONS' | 'QUERY' | 'POST' | 'PUT' | 'PATCH' | 'DELETE'
  path: `/${string}`
  fields?: readonly Field[]
  body?: {
    example: (context: DocumentContext, fields: FieldValues) => object
    hint?: string
    rows?: number
    refreshExample?: boolean
  }
  submitLabel?: string
  onSuccess?: (context: DocumentContext, data: Record<string, unknown>) => DocumentContext & { clearNode?: boolean }
}

const handle = { name: 'handle', label: '文書ハンドル', required: true, pathSegment: 'h' } as const
const node = { name: 'node', label: 'ノードキー', required: true, remember: true } as const
const heading = { name: 'heading', label: '見出し', query: true, remember: true } as const
const include = { name: 'include', label: '追加情報', kind: 'checkboxes', query: true,
  choices: { description: 'Markdown概要', snippet: '本文の抜粋' } } as const
const locatorByKey = { field: 'locatorMode', value: 'key' }

function readHandle(context: DocumentContext, handle: unknown, revision: unknown) {
  return typeof handle === 'string' ? { handle, revision: asString(revision), clearNode: true } : context
}

function asString(value: unknown) {
  return typeof value === 'string' ? value : undefined
}

function readRevision(context: DocumentContext, revision: unknown, clearTempId = false) {
  return typeof revision === 'string' ? { ...context, revision, tempId: clearTempId ? undefined : context.tempId } : context
}

export const externalApiOperations = {
  search: {
    label: '検索', method: 'QUERY', path: '/search', body: { example: () => ({ query: '' }) },
  },
  searchOptions: { label: '検索の対応メソッドと本文形式', method: 'OPTIONS', path: '/search' },
  resolve: {
    label: '文書URL・キーの解決', method: 'POST', path: '/handles',
    body: { example: () => ({ url: '' }), hint: '本文の url に文書URLを指定するか、key に文書UUIDを指定してください。' },
    onSuccess: (context, data) => readHandle(context, data.handle, data.revision),
  },
  handle: {
    label: 'ハンドル詳細の取得', method: 'GET', path: '/handles/{h}', fields: [handle, include],
    onSuccess: (context, data) => readRevision(context,
      isObject(data.document) && 'revision' in data.document ? data.document.revision : data.revision),
  },
  metadata: {
    label: '文書のメタデータ', method: 'GET', path: '/documents/{h}/metadata', fields: [handle],
    onSuccess: (context, data) => readRevision(context, data.revision),
  },
  relations: {
    label: '周辺関係の取得', method: 'GET', path: '/documents/{h}/relations', fields: [
      handle,
      { name: 'relation', label: '関係の種類', kind: 'select', choices: externalApiRelations, query: true },
      { name: 'hops', label: 'ホップ数（任意）', placeholder: '3 または 2..=3', query: true },
      { name: 'limit', label: '取得件数（任意）', kind: 'number', min: 1, max: 100, placeholder: '25', query: true },
      { name: 'cursor', label: 'カーソル（任意）', placeholder: 'next_cursor', query: true },
      include,
    ],
  },
  nodes: {
    label: 'ノード一覧・見出し検索', method: 'GET', path: '/documents/{h}/nodes',
    fields: [handle, { ...heading, label: '見出し（任意）' }],
  },
  node: {
    label: 'ノードの取得', method: 'GET', path: '/documents/{h}/nodes/{n}', fields: [handle, { ...node, pathSegment: 'n' }],
  },
  section: {
    label: '見出しで節を取得', method: 'GET', path: '/documents/{h}/section',
    fields: [handle, { ...heading, required: true, preserveWhitespace: true },
      { name: 'occurrence', label: '同名の節の出現順（任意）', kind: 'number', min: 1, placeholder: '1', query: true }],
  },
  ssdf: { label: '文書の SSDF', method: 'GET', path: '/documents/{h}/ssdf', fields: [handle] },
  locatorSsdf: {
    label: '文書URL・UUIDで SSDF を取得', method: 'GET', path: '/ssdf', fields: [
      { name: 'locatorMode', label: '文書の指定方法', kind: 'select', choices: { url: '文書URL', key: '文書UUID' }, remember: true },
      { name: 'url', label: '文書URL', query: true, required: true, when: { field: 'locatorMode', value: 'url' } },
      { name: 'key', label: '文書UUID', query: true, required: true, when: locatorByKey },
      { name: 'kind', label: '文書種別（任意）', kind: 'select', choices: { '': '指定なし', book: 'Book', page: 'Page', tag: 'Tag' },
        query: true, when: locatorByKey },
      { name: 'workshop_key', label: 'Workshop UUID（任意）', query: true, when: locatorByKey },
      { name: 'book_key', label: 'Book UUID（任意）', query: true, when: locatorByKey },
    ],
  },
  export: {
    label: 'エクスポート', method: 'GET', path: '/documents/{h}/export', fields: [
      handle,
      { name: 'format', label: '形式', kind: 'select', choices: { markdown: 'Markdown', html: 'HTML', json: 'JSON' }, query: true, remember: true },
      { name: 'part', label: '出力範囲', kind: 'select', choices: { document: '文書', metadata: 'メタデータ', node: 'ノード' }, query: true, remember: true },
      { ...node, query: true, when: { field: 'part', value: 'node' } },
    ],
  },
  create: {
    label: 'Page を作成', method: 'POST', path: '/pages', submitLabel: '作成を送信',
    body: {
      hint: '指定した parent_handle の下に Page を作成します。', rows: 12, refreshExample: true,
      example: context => ({
        parent_handle: context.handle, request_id: crypto.randomUUID(), title: '',
        body: {
          schema_version: 1,
          'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [] },
        },
      }),
    },
    onSuccess: (context, data) => readHandle(context, data.document_handle, data.revision),
  },
  update: {
    label: '文書を更新', method: 'PATCH', path: '/documents/{h}', fields: [handle], submitLabel: '更新を送信',
    body: {
      hint: '更新は実際の文書に保存されます。対象ハンドルと変更内容を確認して送信してください。', refreshExample: true,
      example: context => ({ request_id: crypto.randomUUID(), base_revision: context.revision ?? '', title: '' }),
    },
    onSuccess: (context, data) => readRevision(context, data.revision),
  },
  reserve: {
    label: 'ノード仮IDの予約', method: 'POST', path: '/documents/{h}/node-reservations', fields: [handle], submitLabel: '予約を送信',
    body: { example: () => ({ request_id: crypto.randomUUID(), count: 1 }) },
    onSuccess: (context, data) => {
      const tempId = Array.isArray(data.temp_ids) ? asString(data.temp_ids[0]) : undefined
      return tempId === undefined ? context : { ...context, tempId }
    },
  },
  edit: {
    label: 'ノード編集', method: 'PATCH', path: '/documents/{h}/nodes', fields: [handle], submitLabel: '編集を送信',
    body: {
      hint: '編集は実際の文書に適用されます。対象ノードと更新内容を確認して送信してください。', rows: 12, refreshExample: true,
      example: (context, fields) => ({
        request_id: crypto.randomUUID(), base_revision: context.revision ?? '',
        operations: [{
          op: 'insert', target: fields.node || '対象のノードキー', position: 'after',
          node: { type: 'paragraph', key: context.tempId, children: [{ type: 'text', text: '追記するテキスト' }] },
        }],
      }),
    },
    onSuccess: (context, data) => readRevision(context, data.revision, true),
  },
} as const satisfies Record<string, Definition>

export type ExternalApiOperation = keyof typeof externalApiOperations

export function externalApiDefinition(operation: ExternalApiOperation): Definition {
  return externalApiOperations[operation]
}

export function fieldValue(field: Field, values: FieldValues) {
  return values[field.name] ?? (field.kind === 'select' ? Object.keys(field.choices)[0] : '')
}

export function visibleFields(definition: Definition, values: FieldValues) {
  const fields = definition.fields ?? []
  return fields.filter(field => {
    const { when } = field
    if (!when) return true
    const condition = fields.find(candidate => candidate.name === when.field)
    return condition !== undefined && fieldValue(condition, values) === when.value
  })
}

export function externalApiRequest(operation: ExternalApiOperation, values: FieldValues, preview = false) {
  const definition = externalApiDefinition(operation)
  let path = '/api/v1/external' + definition.path
  const query = new URLSearchParams()
  for (const field of visibleFields(definition, values)) {
    const raw = fieldValue(field, values)
    const text = typeof raw === 'string' ? raw : raw.join(',')
    const value = text.trim()
    if (!value || (field.pathSegment && (value === '.' || value === '..'))) {
      if (field.required && !preview) throw new AuthInputError(`${field.label}を入力してください。`)
      continue
    }
    if (field.pathSegment) path = path.replace(`{${field.pathSegment}}`, encodeURIComponent(value.replace(/[\uD800-\uDFFF]/gu, '\uFFFD')))
    if (field.query) query.set(field.name, field.preserveWhitespace ? text : value)
  }
  return { method: definition.method, path: query.size ? path + '?' + query : path }
}

export async function verifyExternalApi(request: ReturnType<typeof externalApiRequest>, bearer: string, source: string | undefined, signal: AbortSignal) {
  const headers: Record<string, string> = {}
  if (request.method !== 'OPTIONS') headers.Authorization = 'Bearer ' + bearerToken(bearer)
  const options: RequestInit = { method: request.method, headers, signal }
  if (source !== undefined) {
    jsonObject(source, 'リクエスト本文に JSON オブジェクトを入力してください。')
    headers['Content-Type'] = 'application/json'
    options.body = source
  }
  const response = await verifierFetch(request.path, options)
  if (request.method === 'OPTIONS' && response.ok) {
    const body = ['Allow', 'Accept-Query'].map(name => name + ': ' + (response.headers.get(name) ?? '—')).join('\n')
    return { status: response.status, body: redactBearer(body, bearer), data: undefined }
  }
  const contentType = responseContentType(response)
  if (contentType === 'application/msgpack' || contentType === 'application/octet-stream') {
    const bytes = await response.arrayBuffer()
    return { status: response.status, body: `${contentType}（${bytes.byteLength} バイト）`, data: undefined }
  }
  const body = await response.text()
  const json = contentType === 'application/json' ? parseJson(body) : undefined
  const display = json === undefined ? body : JSON.stringify(json, null, 2)
  return { status: response.status, body: redactBearer(display, bearer), data: response.ok && isObject(json) ? json : undefined }
}
