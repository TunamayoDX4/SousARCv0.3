import { apiPath } from '../publicPath.ts'
import { ReaderHttpError } from './api.ts'
import type { EditableBody, Entry } from './types.ts'

type Counts = { pages: number; tags: number; images: number; warnings: string[] }
export type Download = Counts & { id: string; filename: string }
export type Upload = Counts & { id: string; root: Entry; workshop_tags: number }
export type Choice = 'current' | 'incoming'
export type Decision = {
  source: string
  target?: string
  action: 'keep' | 'replace' | 'copy' | 'merge'
  title?: string
  choices?: Record<string, Choice>
}
export type Content = {
  title: string
  short_summary: string | null
  overview_markdown: string | null
  body: EditableBody | null
}
export type Conflict = {
  key: string
  label: string
  diff: { kind: 'equal' | 'delete' | 'insert'; text: string }[]
}
export type PreviewItem = {
  source: string
  entry: Entry
  action: Decision['action'] | 'add' | 'conflict'
  candidates: Entry[]
  added_tags?: string[]
  can_merge: boolean
  conflicts: Conflict[]
  current: Content | null
  incoming: Content | null
  result: Content | null
}
export type Preview = { plan_id: string | null; items: PreviewItem[]; warnings: string[]; images: number }
export type PreviewRequest = {
  workshop_key: string
  target_key: string | null
  reflect_workshop_tags: boolean
  decisions: Decision[]
}
export type Applied = { entry: Entry; changed: string[]; count: number }
export type ApplyRequest = { plan_id: string; request_id: string }

const downloads = '/document-downloads'
const uploads = '/document-uploads'
const uploadPath = (id: string) => uploads + '/' + encodeURIComponent(id)

class TransferError extends ReaderHttpError {
  readonly detail: string
  constructor(status: number, detail: string) {
    super(status)
    this.detail = detail
  }
}

export function transferProblem(error: unknown) {
  if (!(error instanceof ReaderHttpError)) return '通信に失敗しました。接続を確認して再試行してください。'
  const messages: Record<number, string> = {
    400: 'ファイルの内容、追加先、選択した項目を確認してください。',
    401: 'ログインし直してください。',
    403: 'この操作を行う権限がありません。',
    404: '対象が見つからないか、ファイルの有効期限が切れました。',
    409: '文書が更新されたか、空き容量が不足しています。',
    413: 'ファイルまたは展開後のデータが上限を超えています。',
    415: '未対応の形式です。旧形式の ZIP や .sarcdoc は使用できません。',
    429: '文書の転送が混み合っています。少し待ってから再試行してください。',
  }
  const message = messages[error.status] ?? '文書の転送に失敗しました。'
  if (!(error instanceof TransferError) || !error.detail) return message
  const reasons = new Map([
    ['stale_plan', 'プレビュー後に文書や画像が更新されました。'],
    ['invalid_image', '同梱された画像を読み込めません。元の画像を確認してください。'],
    ['quota_exceeded', '画像の保存容量が不足しています。'],
    ['missing_image', '文書が参照する画像の原本が見つかりません。画像を確認してからダウンロードしてください。'],
    ['invalid_target', 'このファイルを追加できる場所を選んでください。'],
  ])
  if (reasons.has(error.detail)) return reasons.get(error.detail)!
  if (['not_found', 'invalid_document', 'legacy_archive', 'too_large', 'transfer_busy', 'transfer_failed',
    'expected_binary'].includes(error.detail)) return message
  return message + ' ' + error.detail
}

async function request(path: string, signal?: AbortSignal, input?: object) {
  const binary = input instanceof File
  const response = await fetch(apiPath(path), {
    credentials: 'same-origin', cache: 'no-store', signal,
    ...(input && {
      method: 'POST', body: binary ? input : JSON.stringify(input),
      headers: {
        Accept: 'application/json', 'X-SousARC-CSRF': '1',
        'Content-Type': binary ? 'application/octet-stream' : 'application/json',
      },
    }),
  })
  signal?.throwIfAborted()
  if (response.status === 401 && typeof window !== 'undefined') window.dispatchEvent(new Event('sousarc-session-expired'))
  if (!response.ok) {
    const data = await response.json().catch(() => null)
    throw new TransferError(response.status, typeof data?.error === 'string' ? data.error : '')
  }
  return response
}

export async function prepareDownload(key: string, include: boolean, signal: AbortSignal): Promise<Download> {
  const response = await request(downloads, signal, { key, format: 'ssdf', include_workshop_tags: include })
  return response.json()
}

export async function downloadFile(id: string, signal: AbortSignal) {
  const response = await request(downloads + '/' + encodeURIComponent(id), signal)
  return response.blob()
}

export async function uploadFile(file: File, signal: AbortSignal): Promise<Upload> {
  const response = await request(uploads, signal, file)
  return response.json()
}

export async function previewUpload(id: string, input: PreviewRequest, signal: AbortSignal): Promise<Preview> {
  const response = await request(uploadPath(id) + '/preview', signal, input)
  return response.json()
}

export async function applyUpload(id: string, input: ApplyRequest, signal: AbortSignal): Promise<Applied> {
  const response = await request(uploadPath(id) + '/apply', signal, input)
  return response.json()
}

export async function cancelUpload(id: string) {
  await request(uploadPath(id) + '/cancel', undefined, {})
}
