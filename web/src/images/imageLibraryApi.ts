import { apiPath } from '../publicPath.ts'
import { imageMediaType } from './imageLibraryModel.ts'
import { imageDeletedEvent, imageUrl, trackDeletedImages, type AccountImage, type ImageList } from './types.ts'

const base = apiPath('/images')
const csrfHeader = 'X-SousARC-CSRF'

export type ImageMetadata = Pick<AccountImage, 'id' | 'display_name' | 'description'>

const errorMessages: Record<string, string> = {
  invalid_request: '入力内容を確認してください。',
  invalid_image: '画像を読み込めません。PNG、JPEG、GIF、WebP 形式の画像を確認してください。',
  too_large: '画像が1ファイルあたりの上限を超えています。',
  quota_exceeded: '画像の保存容量が不足しています。',
  duplicate_id: '同じ画像 ID が使用されています。別の ID を入力してください。',
  conflict: '画像情報が変更されています。最新の情報を取得してからやり直してください。',
  not_found: '画像が見つかりません。',
  unavailable: '画像サービスを利用できません。時間をおいてお試しください。',
  unauthenticated: 'セッションの有効期限が切れました。ログインしてください。',
  forbidden: '画像を操作する権限がありません。',
  connection: '通信に失敗しました。接続を確認してもう一度お試しください。',
}

export class ImageLibraryError extends Error {
  readonly code: string

  constructor(code: string) {
    const reason = Object.hasOwn(errorMessages, code) ? code : 'unavailable'
    super(errorMessages[reason])
    this.code = reason
  }
}

export function imageErrorMessage(error: unknown): string {
  return error instanceof ImageLibraryError ? error.message : errorMessages.unavailable
}

function responseError(status: number, payload: unknown): ImageLibraryError {
  if (status === 401) {
    if (typeof window !== 'undefined') window.dispatchEvent(new Event('sousarc-session-expired'))
    return new ImageLibraryError('unauthenticated')
  }
  if (typeof payload === 'object' && payload !== null && 'error' in payload && typeof payload.error === 'string') {
    return new ImageLibraryError(payload.error)
  }
  if (status === 403) return new ImageLibraryError('forbidden')
  if (status === 413) return new ImageLibraryError('too_large')
  return new ImageLibraryError('unavailable')
}

async function request(url: string, options: RequestInit): Promise<Response> {
  let response: Response
  try {
    response = await fetch(url, { ...options, credentials: 'same-origin', cache: 'no-store' })
  } catch {
    throw new ImageLibraryError('connection')
  }
  if (!response.ok) {
    const payload = await response.json().catch(() => undefined)
    if (options.signal?.aborted) throw options.signal.reason
    throw responseError(response.status, payload)
  }
  return response
}

async function json<Result>(response: Response): Promise<Result> {
  const result = await response.json().catch(() => undefined)
  if (!result || typeof result !== 'object') throw new ImageLibraryError('connection')
  return result
}

export async function listImages(q: string, cursor: string | undefined, signal: AbortSignal): Promise<ImageList> {
  const query = new URLSearchParams()
  if (q) query.set('q', q)
  if (cursor) query.set('cursor', cursor)
  const result = await json<ImageList>(await request(query.size ? base + '?' + query : base, { signal }))
  if (!Array.isArray(result.images) || (result.next_cursor != null
    && (typeof result.next_cursor !== 'string' || !result.next_cursor))) throw new ImageLibraryError('connection')
  return result
}

function write(url: string, fields: object, signal: AbortSignal) {
  return request(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', [csrfHeader]: '1' },
    body: JSON.stringify(fields),
    signal,
  })
}

export async function saveImageMetadata(image: AccountImage, metadata: ImageMetadata, signal: AbortSignal): Promise<AccountImage> {
  return json(await write(imageUrl(image.key) + '/metadata', { ...metadata, revision: image.revision }, signal))
}

export async function deleteImage(image: AccountImage, signal: AbortSignal): Promise<void> {
  const response = await write(imageUrl(image.key) + '/delete', { revision: image.revision }, signal)
  if (response.status !== 204) throw new ImageLibraryError('connection')
  if (!signal.aborted) {
    trackDeletedImages(window)
    window.dispatchEvent(new CustomEvent(imageDeletedEvent, { detail: image.key }))
  }
}

export function uploadImage(requestId: string, file: File, metadata: ImageMetadata, signal: AbortSignal,
  onProgress: (percentage: number | undefined) => void): Promise<AccountImage> {
  const form = new FormData()
  form.set('request_id', requestId)
  form.set('id', metadata.id)
  form.set('display_name', metadata.display_name)
  form.set('description', metadata.description)
  // Some systems provide a generic file type. Supply a format hint for
  // multipart, then let the authority check the signature and decode it.
  const mime = imageMediaType(file)
  if (mime && mime !== file.type) form.set('file', file.slice(0, file.size, mime), file.name)
  else form.set('file', file)

  return new Promise((resolve, reject) => {
    if (signal.aborted) {
      reject(signal.reason)
      return
    }
    const xhr = new XMLHttpRequest()
    const abort = () => xhr.abort()
    const cleanup = () => signal.removeEventListener('abort', abort)
    const failed = () => {
      cleanup()
      reject(new ImageLibraryError('connection'))
    }
    xhr.upload.onprogress = event => {
      onProgress(event.lengthComputable && event.total > 0 ? Math.round(event.loaded / event.total * 100) : undefined)
    }
    xhr.onerror = failed
    xhr.ontimeout = failed
    xhr.onabort = () => {
      cleanup()
      reject(signal.reason ?? new ImageLibraryError('connection'))
    }
    xhr.onload = () => {
      cleanup()
      if (xhr.status < 200 || xhr.status >= 300) reject(responseError(xhr.status, xhr.response))
      else if (typeof xhr.response?.key === 'string') resolve(xhr.response)
      else reject(new ImageLibraryError('connection'))
    }
    try {
      xhr.open('POST', base)
      xhr.setRequestHeader(csrfHeader, '1')
      xhr.responseType = 'json'
      signal.addEventListener('abort', abort, { once: true })
      xhr.send(form)
    } catch {
      failed()
    }
  })
}
