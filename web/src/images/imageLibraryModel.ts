import { hasSummaryLineBreak } from '../descriptions.ts'
import type { AccountImage, ImageList } from './types.ts'
import type { ImageMetadata } from './imageLibraryApi.ts'

export const imageNameLimit = 60
export const imageDescriptionLimit = 600
const imageIdPattern = /^[A-Za-z0-9_-]{1,32}$/
const fileMediaTypes = new Map([
  ['png', 'image/png'], ['apng', 'image/png'], ['jpg', 'image/jpeg'], ['jpeg', 'image/jpeg'],
  ['gif', 'image/gif'], ['webp', 'image/webp'],
])
const imageMediaTypes = new Set([...fileMediaTypes.values(), 'image/apng'])
export const imageFileAccept = [...imageMediaTypes, ...Array.from(fileMediaTypes.keys(), ext => '.' + ext)].join(',')
const imageFileExtension = /\.(?:png|apng|jpe?g|gif|webp)$/i

export function imageMetadataInput(image: ImageMetadata): ImageMetadata {
  return { id: image.id, display_name: image.display_name, description: image.description }
}

export async function imageMetadataProblem(metadata: ImageMetadata, measure: (value: string) => Promise<number>): Promise<string> {
  if (!imageIdPattern.test(metadata.id)) return '画像 ID は半角英数字、ハイフン、アンダースコアで1〜32文字にしてください。'
  if (!metadata.display_name.trim()) return '画像名を入力してください。'
  if (hasSummaryLineBreak(metadata.display_name)) return '画像名は1行で入力してください。'
  try {
    if (await measure(metadata.display_name) > imageNameLimit) return '画像名は半角換算60以内で入力してください。'
    if (metadata.description && await measure(metadata.description) > imageDescriptionLimit) {
      return '説明は半角換算600以内で入力してください。'
    }
  } catch {
    return '入力の長さを確認できませんでした。もう一度お試しください。'
  }
  return ''
}

export function initialImageMetadata(filename: string, ids: ReadonlySet<string>): ImageMetadata {
  const stem = filename.replace(imageFileExtension, '')
  const prefix = stem.replace(/[^A-Za-z0-9_-]+/g, '-').replace(/^-+|-+$/g, '') || 'image'
  let id = prefix.slice(0, 32)
  for (let copy = 2; ids.has(id); copy++) {
    const suffix = '-' + copy
    id = prefix.slice(0, 32 - suffix.length) + suffix
  }
  const name = stem.replace(/[\n\r\u000b\u000c\u0085\u2028\u2029]+/g, ' ').trim()
  const display_name = /^[ -~]*$/.test(name) ? name.slice(0, imageNameLimit) : Array.from(name).slice(0, imageNameLimit / 2).join('')
  return { id, display_name: display_name || id, description: '' }
}

export function imageMediaType(file: File): string | undefined {
  if (file.type === 'image/apng') return 'image/png'
  if (file.type && file.type !== 'application/octet-stream') return file.type
  const extension = file.name.match(imageFileExtension)?.[0].slice(1).toLowerCase()
  return extension && fileMediaTypes.get(extension)
}

export function canPreviewImageFile(file: File): boolean {
  return imageMediaTypes.has(imageMediaType(file) ?? '')
}

export function imageFileProblem(file: File, maxBytes: number | undefined): string {
  if (!file.size) return '空のファイルは登録できません。'
  if (maxBytes !== undefined && file.size > maxBytes) return '画像が1ファイルあたりの上限を超えています。'
  if (!canPreviewImageFile(file)) return 'PNG、JPEG、GIF、WebP 形式の画像を選択してください。'
  return ''
}

export function appendImagePage(previous: ImageList, page: ImageList): ImageList {
  const byKey = new Map(previous.images.map(image => [image.key, image]))
  for (const image of page.images) byKey.set(image.key, image)
  return { ...page, images: [...byKey.values()] }
}

export function replaceListedImage(list: ImageList | null, image: AccountImage): ImageList | null {
  return list && { ...list, images: list.images.map(entry => entry.key === image.key ? image : entry) }
}

const decimal = new Intl.NumberFormat('ja-JP', { maximumFractionDigits: 1 })

export function formatImageBytes(bytes: number): string {
  if (bytes < 1024) return decimal.format(bytes) + ' B'
  if (bytes < 1024 ** 2) return decimal.format(bytes / 1024) + ' KiB'
  if (bytes < 1024 ** 3) return decimal.format(bytes / 1024 ** 2) + ' MiB'
  return decimal.format(bytes / 1024 ** 3) + ' GiB'
}
