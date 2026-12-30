import { apiPath } from '../publicPath.ts'

/** The same asset can appear with different settings in different places. */
export interface ImageSettings {
  image_key: string
  viewer_enabled: boolean
  alt: string
  element_description: string
  thumbnail?: { width?: string; height?: string }
}

export interface AccountImage {
  key: string
  id: string
  display_name: string
  description: string
  media_type: string
  size_bytes: number
  width: number
  height: number
  created_at: number
  revision: string
}

export interface ImageList {
  images: AccountImage[]
  used_bytes: number
  reserved_bytes: number
  quota_bytes: number
  max_upload_bytes: number
  next_cursor?: string | null
}

export function imageUrl(key: string): string {
  return apiPath('/images/' + encodeURIComponent(key))
}

export const imageDeletedEvent = 'sousarc-image-deleted'

const deletedByWindow = new WeakMap<Window, Set<string>>()

/** Keep deleted references unavailable even when a reader or editor view is remounted. */
export function trackDeletedImages(owner: Window) {
  const known = deletedByWindow.get(owner)
  if (known) return known
  const deleted = new Set<string>()
  owner.addEventListener(imageDeletedEvent, event => {
    const key = (event as CustomEvent<unknown>).detail
    if (typeof key === 'string') deleted.add(key)
  })
  deletedByWindow.set(owner, deleted)
  return deleted
}

/** Bound the same original in both the editor and the reader, without cropping. */
export function imageBounds(thumbnail?: ImageSettings['thumbnail'], maxWidth = '100%') {
  return {
    maxWidth: thumbnail?.width ? `min(${maxWidth}, ${thumbnail.width})` : maxWidth,
    maxHeight: thumbnail?.height ?? '',
  }
}
