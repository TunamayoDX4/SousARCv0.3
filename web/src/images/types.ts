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
  return '/api/v1/images/' + encodeURIComponent(key)
}

export const imageDeletedEvent = 'sousarc-image-deleted'

/** Bound the same original in both the editor and the reader, without cropping. */
export function imageBounds(thumbnail?: ImageSettings['thumbnail']) {
  return {
    maxWidth: thumbnail?.width ? `min(100%, ${thumbnail.width})` : '100%',
    maxHeight: thumbnail?.height ?? '',
  }
}
