import { useEffect, useRef, useState, type SyntheticEvent } from 'react'
import { ImageViewer } from './ImageViewer'
import { imageBounds, imageDeletedEvent, imageUrl, type ImageSettings } from './types'

export function ImageFigure({ settings }: { settings: ImageSettings }) {
  return <Figure key={settings.image_key} settings={settings} />
}

function Figure({ settings }: { settings: ImageSettings }) {
  const { alt, element_description: caption, image_key: key, thumbnail, viewer_enabled: enabled } = settings
  const [unavailable, setUnavailable] = useState(false)
  const [open, setOpen] = useState(false)
  const trigger = useRef<HTMLButtonElement>(null)
  const src = imageUrl(key)

  function unavailableImage() {
    setUnavailable(true)
    setOpen(false)
  }

  useEffect(() => {
    function deleted(event: Event) {
      if ((event as CustomEvent<string>).detail === key) unavailableImage()
    }
    window.addEventListener(imageDeletedEvent, deleted)
    return () => window.removeEventListener(imageDeletedEvent, deleted)
  }, [key])

  const bounds = imageBounds(thumbnail)
  const image = <img className="reader-image__image" src={src} alt={alt} loading="lazy" draggable={false}
    style={bounds} onError={unavailableImage} />

  function keepViewerEventInModal(event: SyntheticEvent<HTMLElement>) {
    // The common window portals to document.body but its events bubble through the reader.
    if (!event.currentTarget.contains(event.target as Node)) event.stopPropagation()
  }

  return <figure className="reader-image" onContextMenu={keepViewerEventInModal}
    onMouseDown={keepViewerEventInModal} onKeyDown={keepViewerEventInModal}>
    {unavailable ? <span className="reader-image__fallback">{alt || '画像を表示できません'}</span>
      : enabled ? <button type="button" ref={trigger} className="reader-image__trigger" aria-haspopup="dialog"
        style={{ maxWidth: bounds.maxWidth }}
        aria-label={alt ? `画像ビューワを開く（${alt}）` : '画像ビューワを開く'} onClick={() => setOpen(true)}>
        {image}
      </button> : image}
    {caption && <figcaption className="reader-image__caption">{caption}</figcaption>}
    {open && enabled && !unavailable && <ImageViewer src={src} alt={alt} caption={caption}
      onClose={() => setOpen(false)} onImageError={unavailableImage} returnFocusRef={trigger} />}
  </figure>
}
