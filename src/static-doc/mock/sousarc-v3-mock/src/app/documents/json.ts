export class DocumentSourceError extends Error {}

export function sourceProblem(error: unknown) {
  return error instanceof DocumentSourceError ? error.message : '再試行してください。'
}

export function readObject(value: unknown, location: string): Record<string, unknown> {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    throw new DocumentSourceError(`「${location}」にはオブジェクトが必要です。`)
  }
  return value as Record<string, unknown>
}

export function readText(value: unknown, location: string): string {
  if (typeof value !== 'string') {
    throw new DocumentSourceError(`「${location}」には文字列が必要です。`)
  }
  return value
}

export function readString(value: unknown, location: string): string {
  const text = readText(value, location)
  if (text.trim() === '') {
    throw new DocumentSourceError(`「${location}」には空でない文字列が必要です。`)
  }
  return text
}

export function readArray(value: unknown, location: string): unknown[] {
  if (!Array.isArray(value)) {
    throw new DocumentSourceError(`「${location}」には配列が必要です。`)
  }
  return value
}

export async function fetchJson(
  assetUrls: Record<string, string>,
  path: string,
  location: string,
  signal?: AbortSignal,
): Promise<unknown> {
  const url = Object.hasOwn(assetUrls, path) ? assetUrls[path] : undefined
  if (!url) throw new DocumentSourceError(`参照先「${location}」が見つかりません。`)

  let response: Response
  try {
    response = await fetch(url, { cache: 'no-store', signal })
  } catch (cause) {
    if (signal?.aborted) throw cause
    throw new DocumentSourceError(`「${location}」を取得できませんでした。`)
  }
  if (!response.ok) {
    throw new DocumentSourceError(`「${location}」を取得できませんでした（HTTP ${response.status}）。`)
  }

  try {
    return await response.json()
  } catch (cause) {
    if (signal?.aborted) throw cause
    throw new DocumentSourceError(`「${location}」のJSON形式を確認してください。`)
  }
}
