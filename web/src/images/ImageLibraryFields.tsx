import { useState } from 'react'
import type { ImageMetadata } from './imageLibraryApi.ts'
import { imageDescriptionLimit, imageNameLimit } from './imageLibraryModel.ts'

export function ImageMetadataFields({ value, onChange }: { value: ImageMetadata; onChange: (metadata: ImageMetadata) => void }) {
  return <div className="image-library__fields">
    <label>画像 ID
      <input value={value.id} spellCheck={false} onChange={event => onChange({ ...value, id: event.target.value })} />
    </label>
    <label>画像名（半角換算{imageNameLimit}まで）
      <input value={value.display_name} onChange={event => onChange({ ...value, display_name: event.target.value })} />
    </label>
    <label>説明（半角換算{imageDescriptionLimit}まで）
      <textarea rows={3} value={value.description}
        onChange={event => onChange({ ...value, description: event.target.value })} />
    </label>
  </div>
}

export function ImagePreview({ src, lazy = false }: { src: string; lazy?: boolean }) {
  const [failed, setFailed] = useState<string>()
  return failed === src
    ? <span className="image-library__preview-error">プレビューを表示できません</span>
    : <img src={src} alt="" loading={lazy ? 'lazy' : undefined} onError={() => setFailed(src)} />
}
