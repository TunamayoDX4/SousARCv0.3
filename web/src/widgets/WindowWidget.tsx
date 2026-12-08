import { useId, useLayoutEffect, useRef, useState } from 'react'
import type { KeyboardEvent, PointerEvent, ReactNode, RefObject, SyntheticEvent } from 'react'
import { createPortal } from 'react-dom'
import './window-widget.css'

export type WindowWidgetProps = {
  mode: 'floating' | 'modal'
  title: string
  children: ReactNode
  actions?: ReactNode
  onClose: () => void
  closeDisabled?: boolean
  className?: string
  returnFocusRef?: RefObject<HTMLElement | null>
}

type Point = { x: number; y: number }

const margin = 8
const moves: Record<string, Point | undefined> = {
  ArrowLeft: { x: -12, y: 0 }, ArrowRight: { x: 12, y: 0 },
  ArrowUp: { x: 0, y: -12 }, ArrowDown: { x: 0, y: 12 },
}

const floatingWindows: HTMLDialogElement[] = []

function raise(frame: HTMLDialogElement) {
  if (floatingWindows.at(-1) === frame) return
  removeFloating(frame)
  floatingWindows.push(frame)
  floatingWindows.forEach((element, index) => {
    // Reader menus use layer 100. Native modals use the browser top layer.
    element.style.zIndex = String(Math.min(20 + index, 99))
  })
}

function removeFloating(frame: HTMLDialogElement) {
  const index = floatingWindows.indexOf(frame)
  if (index >= 0) floatingWindows.splice(index, 1)
}

function place(frame: HTMLDialogElement, requested: Point | null): Point {
  const viewport = window.visualViewport
  const left = (viewport?.offsetLeft ?? 0) + margin
  const top = (viewport?.offsetTop ?? 0) + margin
  const width = Math.max(0, (viewport?.width ?? document.documentElement.clientWidth) - 2 * margin)
  const height = Math.max(0, (viewport?.height ?? document.documentElement.clientHeight) - 2 * margin)
  frame.style.setProperty('--window-widget-available-width', `${width}px`)
  frame.style.setProperty('--window-widget-available-height', `${height}px`)
  const rect = frame.getBoundingClientRect()
  const x = Math.max(left, Math.min(requested?.x ?? left + (width - rect.width) / 2, left + width - rect.width))
  const y = Math.max(top, Math.min(requested?.y ?? top + (height - rect.height) / 2, top + height - rect.height))
  frame.style.left = `${x}px`
  frame.style.top = `${y}px`
  return { x, y }
}

function WindowFrame({ mode, title, children, actions, onClose, closeDisabled, className, returnFocusRef, opener }:
  WindowWidgetProps & { opener: HTMLElement | null }) {
  const floating = mode === 'floating'
  const titleId = useId()
  const frameRef = useRef<HTMLDialogElement>(null)
  const titleRef = useRef<HTMLHeadingElement>(null)
  const [contentReady, setContentReady] = useState(floating)
  const focusTarget = useRef(returnFocusRef)
  const position = useRef<Point | null>(null)
  const drag = useRef<(Point & { pointerId: number }) | null>(null)
  const requestingClose = useRef(false)

  useLayoutEffect(() => { focusTarget.current = returnFocusRef }, [returnFocusRef])
  useLayoutEffect(() => {
    const frame = frameRef.current!
    if (floating) raise(frame)
    else {
      frame.showModal()
      // React の autoFocus が、表示済みのダイアログ内で実行されるようにする。
      setContentReady(true)
    }

    function reclamp() {
      const next = place(frame, position.current)
      if (position.current) position.current = next
    }
    reclamp()
    if (!floating || !frame.contains(document.activeElement)) titleRef.current?.focus({ preventScroll: true })

    const observer = new ResizeObserver(reclamp)
    observer.observe(frame)
    const viewport = window.visualViewport
    window.addEventListener('resize', reclamp)
    viewport?.addEventListener('resize', reclamp)
    viewport?.addEventListener('scroll', reclamp)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', reclamp)
      viewport?.removeEventListener('resize', reclamp)
      viewport?.removeEventListener('scroll', reclamp)
      const active = document.activeElement
      const restore = requestingClose.current || frame.contains(active) || active === document.body
      if (floating) removeFloating(frame)
      else frame.close()
      const afterClose = document.activeElement

      // この要素を再利用する StrictMode の再実行や、呼び出し元が次の画面に移したフォーカスを尊重する。
      if (restore) queueMicrotask(() => {
        if (frame.isConnected || (document.activeElement !== afterClose && document.activeElement !== document.body)) return
        const explicit = focusTarget.current?.current
        if (explicit?.isConnected) explicit.focus({ preventScroll: true })
        if (document.activeElement !== explicit && opener?.isConnected) opener.focus({ preventScroll: true })
      })
    }
  }, [floating, opener])

  function requestClose() {
    if (closeDisabled || requestingClose.current) return
    requestingClose.current = true
    try {
      onClose()
    } finally {
      queueMicrotask(() => { requestingClose.current = false })
    }
  }

  function escape(event: KeyboardEvent<HTMLDialogElement>) {
    if (event.key !== 'Escape' || event.defaultPrevented || !event.currentTarget.contains(event.target as Node)) return
    event.stopPropagation()
    if (event.repeat || event.nativeEvent.isComposing || event.keyCode === 229) {
      event.preventDefault()
    } else if (floating) {
      event.preventDefault()
      requestClose()
    }
  }

  function cancel(event: SyntheticEvent<HTMLDialogElement>) {
    if (event.target !== event.currentTarget) return
    event.preventDefault()
    event.stopPropagation()
    requestClose()
  }

  function moveBy(x: number, y: number) {
    const frame = frameRef.current!
    const rect = frame.getBoundingClientRect()
    position.current = place(frame, { x: rect.left + x, y: rect.top + y })
  }

  function moveWithKey(event: KeyboardEvent<HTMLButtonElement>) {
    const step = moves[event.key]
    if (!step || event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.nativeEvent.isComposing) return
    event.preventDefault()
    event.stopPropagation()
    moveBy(step.x, step.y)
  }

  function startDrag(event: PointerEvent<HTMLButtonElement>) {
    if (!event.isPrimary || event.button !== 0 || drag.current) return
    event.preventDefault()
    event.currentTarget.focus({ preventScroll: true })
    event.currentTarget.setPointerCapture(event.pointerId)
    drag.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY }
  }

  function dragWindow(event: PointerEvent<HTMLButtonElement>) {
    const previous = drag.current
    if (previous?.pointerId !== event.pointerId) return
    moveBy(event.clientX - previous.x, event.clientY - previous.y)
    drag.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY }
  }

  function stopDrag(event: PointerEvent<HTMLButtonElement>) {
    if (drag.current?.pointerId === event.pointerId) drag.current = null
  }

  function activate(event: SyntheticEvent<HTMLDialogElement>) {
    if (event.currentTarget.contains(event.target as Node)) raise(event.currentTarget)
  }

  return <dialog ref={frameRef} open={floating || undefined} aria-modal={floating ? undefined : true} aria-labelledby={titleId}
    className={`window-widget window-widget--${mode}${className ? ' ' + className : ''}`}
    onKeyDown={escape} onCancel={floating ? undefined : cancel}
    onPointerDownCapture={floating ? activate : undefined} onFocus={floating ? activate : undefined}>
    <header className="window-widget__header">
      <h2 id={titleId} ref={titleRef} tabIndex={-1} className="window-widget__title">{title}</h2>
      {floating && <button type="button" className="window-widget__move" aria-label="ウィンドウを移動"
        aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight" onKeyDown={moveWithKey}
        onPointerDown={startDrag} onPointerMove={dragWindow} onPointerUp={stopDrag} onPointerCancel={stopDrag}
        onLostPointerCapture={stopDrag} />}
      {actions != null && <div className="window-widget__actions">{actions}</div>}
      <button type="button" className="window-widget__close" aria-label="閉じる" disabled={closeDisabled} onClick={requestClose}>×</button>
    </header>
    {contentReady && <div className="window-widget__body">{children}</div>}
  </dialog>
}

export function WindowWidget(props: WindowWidgetProps) {
  const [mount, setMount] = useState<{ portal: HTMLElement; opener: HTMLElement | null }>()
  useLayoutEffect(() => {
    // ポータル内の要素がマウント時にフォーカスを取る前に、呼び出し元を記録する。
    const active = document.activeElement
    setMount({ portal: document.body, opener: active instanceof HTMLElement ? active : null })
  }, [])
  return mount ? createPortal(<WindowFrame key={props.mode} {...props} opener={mount.opener} />, mount.portal) : null
}
