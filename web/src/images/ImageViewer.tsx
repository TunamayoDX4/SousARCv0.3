import type { RefObject } from 'react'
import { WindowWidget } from '../widgets/WindowWidget'
import { useViewer } from './useViewer'
import { scale } from './viewerMachine'
import './image-viewer.css'

const percentage = new Intl.NumberFormat('ja', { style: 'percent', maximumSignificantDigits: 3 })

type ViewerProps = {
  src: string
  alt: string
  caption: string
  onClose: () => void
  onImageError: () => void
  returnFocusRef: RefObject<HTMLButtonElement | null>
}

export function ImageViewer({ src, alt, caption, onClose, onImageError, returnFocusRef }: ViewerProps) {
  const { stack, dispatch, stageRef, keyDown } = useViewer(onClose, onImageError)
  const view = stack[0]?.kind === 'viewing' ? stack[0] : undefined
  const ratio = view ? scale(view) : 1

  return <WindowWidget mode="modal" className="image-viewer" title="画像ビューワ"
    onClose={() => dispatch({ type: 'close' })} returnFocusRef={returnFocusRef}>
    <div className="image-viewer__content" onKeyDown={keyDown}>
      <div className="image-viewer__toolbar">
        <button type="button" disabled={!view} onClick={() => dispatch({ type: 'reset', zoom: 'fit' })}
          aria-keyshortcuts="0">ウィンドウに合わせる</button>
        <button type="button" disabled={!view} onClick={() => dispatch({ type: 'reset', zoom: 1 })}
          aria-keyshortcuts="1">原寸</button>
        <button type="button" disabled={!view} onClick={() => dispatch({ type: 'zoom', steps: 1 })}
          aria-label="拡大" aria-keyshortcuts="+ =">＋</button>
        <button type="button" disabled={!view} onClick={() => dispatch({ type: 'zoom', steps: -1 })}
          aria-label="縮小" aria-keyshortcuts="-">−</button>
        <output aria-label="倍率">{view ? percentage.format(ratio) : '—'}</output>
      </div>
      <div className="image-viewer__stage" ref={stageRef} role="region" aria-label="画像の表示領域" tabIndex={0}
        aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown" data-dragging={stack[1]?.kind === 'panning' || undefined}
        onAuxClick={event => event.preventDefault()} onContextMenu={event => event.preventDefault()}>
        <img src={src} alt={alt} hidden={!view} draggable={false} onError={() => dispatch({ type: 'error' })}
          onLoad={event => {
            const { naturalWidth: width, naturalHeight: height } = event.currentTarget
            dispatch({ type: 'loaded', natural: { width, height } })
          }} style={view && {
            width: view.natural.width * ratio, height: view.natural.height * ratio,
            transform: `translate(-50%, -50%) translate(${view.offset.x}px, ${view.offset.y}px)`,
          }} />
        {!view && <span role="status">読み込み中…</span>}
      </div>
      {caption && <p className="image-viewer__caption" tabIndex={0}>{caption}</p>}
    </div>
  </WindowWidget>
}
