import type { AccountImage, ImageSettings } from '../images/types.ts'

export const imageAltLimit = 60
export const imageDescriptionLimit = 200

const imageKey = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
const altLineBreak = /[\r\n\u2028\u2029]/u

export function defaultImageSettings(image: AccountImage): ImageSettings {
  return { image_key: image.key, viewer_enabled: true, alt: image.display_name, element_description: '' }
}

export function validThumbnailDimension(dimension: string) {
  return /^[0-9]{1,5}(?:\.[0-9]{1,3})?(?:px|em)$/.test(dimension) && parseFloat(dimension) > 0
}

export function validImageThumbnail(thumbnail: ImageSettings['thumbnail']) {
  if (!thumbnail) return true
  const { width, height } = thumbnail
  return (width !== undefined || height !== undefined) &&
    [width, height].every(value => value === undefined || typeof value === 'string' && validThumbnailDimension(value))
}

export function imageTextIssue(settings: ImageSettings, altUnits: number, descriptionUnits: number) {
  if (altLineBreak.test(settings.alt)) return 'Alt は1行で入力してください。'
  if (altUnits > imageAltLimit) return 'Alt は半角換算60以内で入力してください。'
  if (descriptionUnits > imageDescriptionLimit) return '画像要素の説明は半角換算200以内で入力してください。'
  return ''
}

export function parseClipboardImage(value: string | undefined): ImageSettings | null {
  if (!value) return null
  try {
    const data: unknown = JSON.parse(value)
    if (!data || typeof data !== 'object') return null
    const { image_key, viewer_enabled, alt, element_description, thumbnail } = data as Partial<ImageSettings>
    if (typeof image_key !== 'string' || !imageKey.test(image_key) || typeof viewer_enabled !== 'boolean' ||
        typeof alt !== 'string' || altLineBreak.test(alt) || typeof element_description !== 'string') return null
    if (thumbnail === undefined) return { image_key, viewer_enabled, alt, element_description }
    if (!thumbnail || typeof thumbnail !== 'object' || !validImageThumbnail(thumbnail)) return null
    const { width, height } = thumbnail
    return { image_key, viewer_enabled, alt, element_description,
      thumbnail: { ...(width !== undefined && { width }), ...(height !== undefined && { height }) } }
  } catch {
    return null
  }
}
