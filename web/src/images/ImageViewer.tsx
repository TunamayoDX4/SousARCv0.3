import { useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type RefObject } from 'react'
import { WindowWidget } from '../widgets/WindowWidget'
import './image-viewer.css'

type Point = { x: number; y: number }
type Size = { width: number; height: number }
type View = { natural: Size; viewport: Size; zoom: number | 'fit'; offset: Point }
type Gesture = { pointerId: number; button: number; start: Point; previous: Point; dragged: boolean }

const centre = { x: 0, y: 0 }
const emptySize = { width: 0, height: 0 }
const zoomStep = 1.25
const dragThreshold = 4
const percentage = new Intl.NumberFormat('ja', { style: 'percent', maximumSignificantDigits: 3 })
const panStep: Record<string, Point | undefined> = {
  ArrowLeft: { x: -40, y: 0 }, ArrowRight: { x: 40, y: 0 },
  ArrowUp: { x: 0, y: -40 }, ArrowDown: { x: 0, y: 40 },
}

function fitZoom({ natural, viewport }: View) {
  if (!natural.width || !viewport.width || !viewport.height) return 1
  return Math.min(viewport.width / natural.width, viewport.height / natural.height)
}

function scale(view: View) {
  return view.zoom === 'fit' ? fitZoom(view) : view.zoom
}

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value))
}

function constrain(view: View): View {
  const zoom = scale(view)
  const x = Math.max(0, (view.natural.width * zoom - view.viewport.width) / 2)
  const y = Math.max(0, (view.natural.height * zoom - view.viewport.height) / 2)
  return { ...view, offset: { x: clamp(view.offset.x, -x, x), y: clamp(view.offset.y, -y, y) } }
}

function zoomBy(view: View, multiplier: number, anchor: Point): View {
  if (!view.natural.width) return view
  const current = scale(view)
  const fit = fitZoom(view)
  const lower = Math.min(current, Math.min(1, fit) / 8)
  const upper = Math.max(current, Math.max(1, fit) * 8)
  const zoom = clamp(current * multiplier, lower, upper)
  const ratio = zoom / current
  return constrain({ ...view, zoom, offset: {
    x: anchor.x - (anchor.x - view.offset.x) * ratio,
    y: anchor.y - (anchor.y - view.offset.y) * ratio,
  } })
}

function pointerOffset(event: MouseEvent | PointerEvent, stage: HTMLDivElement): Point {
  const bounds = stage.getBoundingClientRect()
  return { x: event.clientX - bounds.left - bounds.width / 2, y: event.clientY - bounds.top - bounds.height / 2 }
}

type ViewerProps = {
  src: string
  alt: string
  caption: string
  onClose: () => void
  onImageError: () => void
  returnFocusRef: RefObject<HTMLButtonElement | null>
}

export function ImageViewer({ onClose, returnFocusRef, ...image }: ViewerProps) {
  return <WindowWidget mode="modal" className="image-viewer" title="画像ビューワ"
    onClose={onClose} returnFocusRef={returnFocusRef}>
    <ViewerContent {...image} />
  </WindowWidget>
}

function ViewerContent({ src, alt, caption, onImageError }: Omit<ViewerProps, 'onClose' | 'returnFocusRef'>) {
  const stage = useRef<HTMLDivElement>(null)
  const gesture = useRef<Gesture | null>(null)
  const [dragging, setDragging] = useState(false)
  const [view, setView] = useState<View>({ natural: emptySize, viewport: emptySize, zoom: 'fit', offset: centre })

  useLayoutEffect(() => {
    const element = stage.current!
    function measure() {
      const { clientWidth: width, clientHeight: height } = element
      setView(current => constrain({ ...current, viewport: { width, height } }))
    }
    function wheel(event: WheelEvent) {
      event.preventDefault()
      const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 32
        : event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? element.clientHeight : 1
      if (!event.deltaY) return
      const anchor = pointerOffset(event, element)
      const multiplier = zoomStep ** clamp(-event.deltaY * unit / 100, -3, 3)
      setView(current => zoomBy(current, multiplier, anchor))
    }
    measure()
    element.focus({ preventScroll: true })
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    element.addEventListener('wheel', wheel, { passive: false })
    return () => {
      observer.disconnect()
      element.removeEventListener('wheel', wheel)
    }
  }, [])

  function reset(zoom: View['zoom']) {
    setView(current => ({ ...current, zoom, offset: centre }))
  }

  function zoom(multiplier: number, anchor = centre) {
    setView(current => zoomBy(current, multiplier, anchor))
  }

  function pan(delta: Point) {
    setView(current => constrain({ ...current,
      offset: { x: current.offset.x + delta.x, y: current.offset.y + delta.y },
    }))
  }

  function startGesture(event: PointerEvent<HTMLDivElement>) {
    if (!event.isPrimary || event.button < 0 || event.button > 2 || gesture.current || !view.natural.width) return
    event.preventDefault()
    event.currentTarget.focus({ preventScroll: true })
    event.currentTarget.setPointerCapture(event.pointerId)
    const start = { x: event.clientX, y: event.clientY }
    gesture.current = { pointerId: event.pointerId, button: event.button, start, previous: start, dragged: false }
  }

  function moveGesture(event: PointerEvent<HTMLDivElement>) {
    const active = gesture.current
    if (active?.pointerId !== event.pointerId) return
    const { clientX: x, clientY: y } = event
    if (!active.dragged) {
      if (Math.hypot(x - active.start.x, y - active.start.y) < dragThreshold) return
      active.dragged = true
      if (active.button === 0) setDragging(true)
    }
    if (active.button === 0) pan({ x: x - active.previous.x, y: y - active.previous.y })
    active.previous = { x, y }
  }

  function cancelGesture(event: PointerEvent<HTMLDivElement>) {
    if (gesture.current?.pointerId !== event.pointerId) return
    gesture.current = null
    setDragging(false)
  }

  function finishGesture(event: PointerEvent<HTMLDivElement>) {
    const active = gesture.current
    if (active?.pointerId !== event.pointerId) return
    moveGesture(event)
    cancelGesture(event)
    if (active.dragged || active.button !== event.button) return
    const anchor = pointerOffset(event, event.currentTarget)
    if (event.button === 1) reset('fit')
    else zoom(event.button === 0 ? zoomStep : 1 / zoomStep, anchor)
  }

  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (!view.natural.width || event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey
      || event.nativeEvent.isComposing) return
    const delta = panStep[event.key]
    if (delta && event.target === stage.current) pan(delta)
    else if (event.key === '0') reset('fit')
    else if (event.key === '1') reset(1)
    else if (event.key === '+' || event.key === '=') zoom(zoomStep)
    else if (event.key === '-') zoom(1 / zoomStep)
    else return
    event.preventDefault()
    event.stopPropagation()
  }

  const ready = view.natural.width > 0
  const ratio = scale(view)

  return <div className="image-viewer__content" onKeyDown={keyDown}>
    <div className="image-viewer__toolbar">
      <button type="button" disabled={!ready} onClick={() => reset('fit')} aria-keyshortcuts="0">ウィンドウに合わせる</button>
      <button type="button" disabled={!ready} onClick={() => reset(1)} aria-keyshortcuts="1">原寸</button>
      <button type="button" disabled={!ready} onClick={() => zoom(zoomStep)} aria-label="拡大" aria-keyshortcuts="+ =">＋</button>
      <button type="button" disabled={!ready} onClick={() => zoom(1 / zoomStep)} aria-label="縮小" aria-keyshortcuts="-">−</button>
      <output aria-label="倍率">{ready ? percentage.format(ratio) : '—'}</output>
    </div>
    <div className="image-viewer__stage" ref={stage} role="region" aria-label="画像の表示領域" tabIndex={0}
      aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown" data-dragging={dragging || undefined}
      onPointerDown={startGesture} onPointerMove={moveGesture} onPointerUp={finishGesture}
      onPointerCancel={cancelGesture} onLostPointerCapture={cancelGesture}
      onAuxClick={event => event.preventDefault()} onContextMenu={event => event.preventDefault()}>
      <img src={src} alt={alt} hidden={!ready} draggable={false} onError={onImageError} onLoad={event => {
        const { naturalWidth: width, naturalHeight: height } = event.currentTarget
        setView(current => constrain({ ...current, natural: { width, height } }))
      }} style={{ width: view.natural.width * ratio, height: view.natural.height * ratio,
        transform: `translate(-50%, -50%) translate(${view.offset.x}px, ${view.offset.y}px)`,
      }} />
      {!ready && <span role="status">読み込み中…</span>}
    </div>
    {caption && <p className="image-viewer__caption" tabIndex={0}>{caption}</p>}
  </div>
}
