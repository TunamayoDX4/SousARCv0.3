import { apiPath } from '../publicPath.ts'
import { AuthInputError } from './api.ts'
import { bearerToken, isImageType, isObject, jsonObject, parseJson, redactBearer, responseContentType, verifierFetch, type VerifierSession } from './verifierTransport.ts'

export const externalApiRelations = {
  hierarchy: '祖先と子孫',
  children: '直下の子 Page',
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
  query?: boolean | string
  required?: boolean
  preserveWhitespace?: boolean
  remember?: boolean
  when?: { field: string; value: string }
  visible?: (values: FieldValues) => boolean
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
    example: (context: DocumentContext, fields: FieldValues, session: VerifierSession) => object
    hint?: string
    rows?: number
    refreshExample?: boolean
    refreshLabel?: string
  }
  submitLabel?: string
  onSuccess?: (context: DocumentContext, data: Record<string, unknown>) => DocumentContext & { clearNode?: boolean }
  sessionResult?: 'state' | 'closed'
}

const handle = { name: 'handle', label: '文書ハンドル', required: true, pathSegment: 'h' } as const
const sessionCode = { name: 'sessionCode', label: '閲覧セッションコード', required: true, pathSegment: 'code' } as const
const node = { name: 'node', label: 'ノードキー', required: true, remember: true } as const
const heading = { name: 'heading', label: '見出し', query: true, remember: true } as const
const include = { name: 'include', label: '追加情報', kind: 'checkboxes', query: true,
  choices: { description: 'Markdown概要', snippet: '本文の抜粋' } } as const
const locatorByKey = { field: 'locatorMode', value: 'key' }
const paginationCursor = { name: 'cursor', label: 'カーソル（任意）', placeholder: 'next_cursor', query: true } as const
const relationFields = [
  { name: 'relation', label: '関係の種類', kind: 'select', choices: externalApiRelations, query: true },
  { name: 'hops', label: 'ホップ数（任意）', placeholder: '3 または 2..=3', query: true },
  { name: 'limit', label: '取得件数（任意）', kind: 'number', min: 1, max: 100, placeholder: '25', query: true },
  paginationCursor,
  include,
] as const satisfies readonly Field[]
const nodeFields = [{ ...heading, label: '見出し（任意）' }] as const
const headingByTitle = { field: 'sectionMode', value: 'title' }
const sectionMode = { name: 'sectionMode', label: '見出しの指定方法', kind: 'select', choices: { title: '見出し名', id: '見出し ID' } } as const
const sectionHeading = { ...heading, required: true, preserveWhitespace: true, when: headingByTitle } as const
const textFormats = { markdown: 'Markdown', text: 'プレーンテキスト' } as const
const documentFormats = { ...textFormats, html: 'HTML', annotated: '注釈付き Markdown（annotated）' } as const

const readResolution = {
  name: 'resolution', label: '文書の参照', kind: 'select', query: true,
  choices: { '': '指定なし（既定は解決済み）', resolved: '解決済み（計算と参照を反映）', source: '原文（式と参照位置を表示）' },
} as const

export const batchExportHint = 'root_handle で起点の Book または Page と配下の Page を取得します。'
  + '個別に選ぶ場合は root_handle を削除し、handles にハンドルの配列を指定します（最大256件、重複不可）。'
  + '既定では計算と参照を反映します。"resolution": "source" で原文も取得できます。"strict": true で診断がある場合に出力を中止します。'

export function batchExportExample(handle = '') {
  return { root_handle: handle, resolution: 'resolved', strict: false }
}

function annotatedFields(field: string): Field[] {
  const when = { field, value: 'annotated' }
  return [
    { name: 'expand_collapses', label: '折りたたみ', kind: 'select', query: true, when,
      choices: { false: '中身を省略', true: 'すべて展開' } },
    { name: 'images', label: '画像情報', kind: 'select', query: true, when,
      choices: { metadata: '挿入情報のみ', links: '取得リンクを含める', none: 'なし' } },
    { name: 'expected_revision', label: '期待する文書の版（任意）', query: true, when, placeholder: 'expected_revision' },
  ]
}

const sectionOptions = [
  { name: 'occurrence', label: '同名の節の出現順（任意）', kind: 'number', min: 1, placeholder: '1', query: true, when: headingByTitle },
  { name: 'heading_id', label: '見出し ID', query: true, required: true, when: { field: 'sectionMode', value: 'id' } },
  { name: 'sectionFormat', label: '形式', kind: 'select', choices: { '': 'JSON（既定）', ...documentFormats }, query: 'format' },
  { ...readResolution, visible: values => typeof values.sectionFormat === 'string' && Object.hasOwn(documentFormats, values.sectionFormat) },
  ...annotatedFields('sectionFormat'),
] as const satisfies readonly Field[]
const sectionFields = [sectionMode, sectionHeading, ...sectionOptions] as const
const currentSectionFields = [
  { ...sectionMode, choices: { current: '現在地の見出し', ...sectionMode.choices } },
  { ...sectionHeading, preserveWhitespace: false },
  ...sectionOptions,
] as const
const indexFields = [
  { name: 'levels', label: '見出しレベル（任意）', placeholder: '2 または 1..=3', query: true },
  paginationCursor,
  { name: 'indexFormat', label: '形式', kind: 'select', choices: { '': 'JSON（既定）', ...textFormats }, query: 'format' },
] as const satisfies readonly Field[]
const exportFields = [
  { name: 'format', label: '形式', kind: 'select', choices: { ...documentFormats, json: 'JSON' }, query: true, remember: true },
  { name: 'part', label: '出力範囲', kind: 'select', choices: { document: '文書', metadata: 'メタデータ', node: 'ノード' }, query: true, remember: true },
  { ...readResolution, visible: values => values.format !== 'json' && values.part !== 'metadata' },
  { ...node, query: true, when: { field: 'part', value: 'node' } },
  ...annotatedFields('format'),
] as const satisfies readonly Field[]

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
    label: '検索', method: 'QUERY', path: '/search', body: { example: () => ({ query: '' }), hint: '表の ID・表示名・説明を検索するには fields に ["table"] を指定します。既定では原文を検索します。参照と関数セルの表示値を検索するには "resolution": "resolved" を追加します。' },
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
    label: '周辺関係の取得', method: 'GET', path: '/documents/{h}/relations', fields: [handle, ...relationFields],
  },
  index: { label: '文書の索引', method: 'GET', path: '/documents/{h}/index', fields: [handle, ...indexFields] },
  nodes: {
    label: 'ノード一覧・見出し検索', method: 'GET', path: '/documents/{h}/nodes',
    fields: [handle, ...nodeFields],
  },
  node: {
    label: 'ノードの取得', method: 'GET', path: '/documents/{h}/nodes/{n}', fields: [handle, { ...node, pathSegment: 'n' }],
  },
  section: {
    label: '見出しで節を取得', method: 'GET', path: '/documents/{h}/section',
    fields: [handle, ...sectionFields],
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
    label: 'エクスポート', method: 'GET', path: '/documents/{h}/export', fields: [handle, ...exportFields],
  },
  batchExport: {
    label: '文書の一括出力', method: 'QUERY', path: '/document-exports',
    body: { example: ({ handle }) => batchExportExample(handle), hint: batchExportHint },
  },
  batchExportOptions: {
    label: '一括出力の対応メソッドと本文形式', method: 'OPTIONS', path: '/document-exports',
  },
  image: {
    label: '文書の画像を取得', method: 'GET', path: '/documents/{h}/images/{n}', fields: [
      handle, { ...node, label: '画像のノードキー', pathSegment: 'n' },
      { name: 'revision', label: '文書の版', required: true, query: true, placeholder: 'revision' },
      { name: 'variant', label: '画像の種類', kind: 'select', query: true, choices: { vision: '縮小版（vision）', stored: '原本（stored）' } },
    ],
  },
  create: {
    label: 'Page を作成', method: 'POST', path: '/pages', submitLabel: '作成を送信',
    body: {
      hint: '指定した parent_handle の下に Page を作成します。本文の schema_version は通常 10、輸出・参照は 11 以上、式言語2（language_version が 2）は 12 以上、部分範囲や文中参照は 13 以上、本文関数・式言語3は 14 以上、式言語4は 15 を指定します。', rows: 12, refreshExample: true,
      example: context => ({
        parent_handle: context.handle, request_id: crypto.randomUUID(), title: '',
        body: {
          schema_version: 10,
          'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [] },
        },
      }),
    },
    onSuccess: (context, data) => readHandle(context, data.document_handle, data.revision),
  },
  update: {
    label: '文書を更新', method: 'PATCH', path: '/documents/{h}', fields: [handle], submitLabel: '更新を送信',
    body: {
      hint: '更新は実際の文書に保存されます。本文の schema_version は保存済みの版以上を指定してください。12 以上で式言語2、13 以上で部分範囲と文中参照、14 以上で本文関数と式言語3、出力ごとの輸出、15 で式言語4が使えます。', refreshExample: true,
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
      hint: '編集は実際の文書に適用されます。対象ノードと更新内容を確認して送信してください。表のキーは header.metadata.key、行は body.rows、セルは cols にあります。式言語2を含む編集結果は v12 以上、部分範囲・文中参照は v13 以上、本文関数・式言語3は v14 以上、式言語4は v15 になります。', rows: 12, refreshExample: true,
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
  createSession: {
    label: '閲覧セッションを開始', method: 'POST', path: '/sessions',
    body: { example: () => ({}), hint: '無操作で失効するまでの秒数を指定する場合は、本文の idle_seconds に設定してください。' },
    sessionResult: 'state',
  },
  listSessions: { label: '閲覧セッション一覧', method: 'GET', path: '/sessions' },
  sessionStatus: {
    label: '閲覧セッションの状態', method: 'GET', path: '/sessions/{code}', fields: [sessionCode], sessionResult: 'state',
  },
  closeSession: {
    label: '閲覧セッションを終了', method: 'DELETE', path: '/sessions/{code}', fields: [sessionCode],
    submitLabel: '閲覧セッションを終了', sessionResult: 'closed',
  },
  moveCursor: {
    label: '閲覧セッションの現在地を移動', method: 'PATCH', path: '/sessions/{code}/cursor', fields: [sessionCode],
    body: {
      example: ({ handle }, _, session) => ({ action: 'open', base_revision: session.revision ?? 0, ...(handle ? { handle } : { key: '' }) }),
      hint: 'base_revision にはセッションの現在の revision を指定します。open では key、url、handle のいずれか一つと任意の heading_id を指定します。first_child、parent、back、forward では移動先の指定は不要です。',
      refreshExample: true, refreshLabel: '現在のセッション情報で入力例を作成',
    },
    sessionResult: 'state',
  },
  sessionCurrent: {
    label: '現在地の文書情報', method: 'GET', path: '/sessions/{code}/current', fields: [sessionCode, include],
  },
  sessionIndex: {
    label: '現在地の索引', method: 'GET', path: '/sessions/{code}/current/index', fields: [sessionCode, ...indexFields],
  },
  sessionRelations: {
    label: '現在地の周辺関係', method: 'GET', path: '/sessions/{code}/current/relations', fields: [sessionCode, ...relationFields],
  },
  sessionExport: {
    label: '現在地のエクスポート', method: 'GET', path: '/sessions/{code}/current/export', fields: [sessionCode, ...exportFields],
  },
  sessionNodes: {
    label: '現在地のノード一覧・見出し検索', method: 'GET', path: '/sessions/{code}/current/nodes', fields: [sessionCode, ...nodeFields],
  },
  sessionNode: {
    label: '現在地のノードを取得', method: 'GET', path: '/sessions/{code}/current/nodes/{n}',
    fields: [sessionCode, { ...node, pathSegment: 'n' }],
  },
  sessionSection: {
    label: '現在地の節', method: 'GET', path: '/sessions/{code}/current/section', fields: [sessionCode, ...currentSectionFields],
  },
  sessionSearch: {
    label: '閲覧セッション内の検索', method: 'QUERY', path: '/sessions/{code}/search', fields: [sessionCode],
    body: {
      example: () => ({ query: '', scope: 'subtree' }),
      hint: 'scope は document（現在の文書）、subtree（現在の文書と配下の Page、既定）、global（PAT の許可範囲全体）から選べます。表の ID・表示名・説明は fields に ["table"] を指定して検索できます。既定では原文を検索します。参照と関数セルの表示値を検索するには "resolution": "resolved" を追加します。',
    },
  },
  sessionSearchOptions: {
    label: '閲覧セッション内検索の対応メソッドと本文形式', method: 'OPTIONS', path: '/sessions/{code}/search', fields: [sessionCode],
  },
} as const satisfies Record<string, Definition>

export type ExternalApiOperation = keyof typeof externalApiOperations

export function externalApiDefinition(operation: ExternalApiOperation): Definition {
  return externalApiOperations[operation]
}

export function fieldValue(field: Field, values: FieldValues) {
  const value = values[field.name]
  if (field.kind === 'select') {
    return typeof value === 'string' && Object.hasOwn(field.choices, value) ? value : Object.keys(field.choices)[0]
  }
  return value ?? ''
}

export function visibleFields(definition: Definition, values: FieldValues) {
  const fields = definition.fields ?? []
  return fields.filter(field => {
    if (field.visible && !field.visible(values)) return false
    const { when } = field
    if (!when) return true
    const condition = fields.find(candidate => candidate.name === when.field)
    return condition !== undefined && fieldValue(condition, values) === when.value
  })
}

export function externalApiRequest(operation: ExternalApiOperation, values: FieldValues, preview = false) {
  const definition = externalApiDefinition(operation)
  if (!preview && (operation === 'export' || operation === 'sessionExport') && values.format === 'annotated' && values.part === 'metadata') {
    throw new AuthInputError('注釈付き Markdown の出力範囲には文書かノードを選択してください。')
  }
  let path = '/external' + definition.path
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
    if (field.query) query.set(typeof field.query === 'string' ? field.query : field.name, field.preserveWhitespace ? text : value)
  }
  return { method: definition.method, path: apiPath(query.size ? path + '?' + query : path) }
}

type ExternalApiResponse = {
  status: number
  body: string
  data?: Record<string, unknown>
  image?: Blob
  index?: { total: string; nextCursor?: string }
}

export async function verifyExternalApi(request: ReturnType<typeof externalApiRequest>, bearer: string, source: string | undefined, signal: AbortSignal): Promise<ExternalApiResponse> {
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
  if (contentType?.startsWith('image/')) {
    const image = await response.blob()
    const body = redactBearer(`${contentType}（${image.size} バイト）`, bearer)
    return { status: response.status, body, data: undefined, image: response.ok && isImageType(contentType) ? image : undefined }
  }
  if (contentType === 'application/msgpack' || contentType === 'application/octet-stream') {
    const bytes = await response.arrayBuffer()
    return { status: response.status, body: `${contentType}（${bytes.byteLength} バイト）`, data: undefined }
  }
  const body = await response.text()
  const json = contentType === 'application/json' ? parseJson(body) : undefined
  const display = json === undefined ? body : JSON.stringify(json, null, 2)
  const total = response.headers.get('X-SousARC-Total')
  const nextCursor = response.headers.get('X-SousARC-Next-Cursor')
  return {
    status: response.status, body: redactBearer(display, bearer), data: response.ok && isObject(json) ? json : undefined,
    ...(response.ok && total !== null && {
      index: { total: redactBearer(total, bearer), nextCursor: nextCursor === null ? undefined : redactBearer(nextCursor, bearer) },
    }),
  }
}
