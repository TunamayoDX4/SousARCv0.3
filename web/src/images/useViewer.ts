import { useCallback, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import { transition } from './viewerMachine'
import type { Point, ViewerAction, ViewerStack } from './viewerState'

const panStep: Record<string, Point | undefined> = {
  ArrowLeft: { x: -40, y: 0 }, ArrowRight: { x: 40, y: 0 },
  ArrowUp: { x: 0, y: -40 }, ArrowDown: { x: 0, y: 40 },
}

function pointerOffset(event: MouseEvent, stage: HTMLDivElement): Point {
  const bounds = stage.getBoundingClientRect()
  return { x: event.clientX - bounds.left - bounds.width / 2, y: event.clientY - bounds.top - bounds.height / 2 }
}

function capture(stage: HTMLDivElement, pointerId: number) {
  try {
    stage.setPointerCapture(pointerId)
    return stage.hasPointerCapture(pointerId)
  } catch {
    return false
  }
}

function release(stage: HTMLDivElement, pointerId: number) {
  try {
    if (stage.hasPointerCapture(pointerId)) stage.releasePointerCapture(pointerId)
  } catch {
    // The browser may already have discarded this pointer.
  }
}

export function useViewer(onClose: () => void, onImageError: () => void) {
  const [stack, setStack] = useState<ViewerStack>([])
  const stackRef = useRef(stack)
  const stage = useRef<HTMLDivElement | null>(null)
  const callbacks = useRef({ onClose, onImageError })
  useLayoutEffect(() => { callbacks.current = { onClose, onImageError } }, [onClose, onImageError])

  const dispatch = useCallback(function dispatch(action: ViewerAction) {
    const before = stackRef.current
    const after = transition(before, action)
    if (before === after) return

    // Capture changes can deliver more events before React renders this stack.
    stackRef.current = after
    setStack(after)

    const element = stage.current
    const previous = before[1]?.pointerId
    const active = after[1]?.pointerId
    if (element && previous !== undefined && previous !== active) release(element, previous)
    if (action.type === 'down' && active !== undefined) {
      element?.focus({ preventScroll: true })
      if (!element || !capture(element, active)) dispatch({ type: 'interrupt', pointerId: active })
    }
    if (before.length && !after.length) {
      if (action.type === 'close') callbacks.current.onClose()
      if (action.type === 'error') callbacks.current.onImageError()
    }
  }, [])

  // WindowWidget mounts its children only after the native modal is open.
  const stageRef = useCallback((element: HTMLDivElement) => {
    stage.current = element
    const listeners = new AbortController()
    const { signal } = listeners

    function measure() {
      const { clientWidth: width, clientHeight: height } = element
      dispatch({ type: 'resize', viewport: { width, height } })
    }
    function wheel(event: WheelEvent) {
      event.preventDefault()
      const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 32
        : event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? element.clientHeight : 1
      if (!event.deltaY) return
      const steps = Math.max(-3, Math.min(3, -event.deltaY * unit / 100))
      dispatch({ type: 'zoom', steps, anchor: pointerOffset(event, element) })
    }
    function sample(event: PointerEvent) {
      return { pointerId: event.pointerId, buttons: event.buttons, point: pointerOffset(event, element) }
    }
    function interrupt() {
      dispatch({ type: 'interrupt' })
    }

    dispatch({ type: 'open' })
    measure()
    element.focus({ preventScroll: true })
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    element.addEventListener('wheel', wheel, { passive: false, signal })
    element.addEventListener('pointerdown', event => {
      if (!event.isPrimary) return
      dispatch({ type: 'down', button: event.button, ...sample(event) })
      if (stackRef.current[1]?.pointerId === event.pointerId) event.preventDefault()
    }, { signal })
    element.addEventListener('pointermove', event => {
      if (stackRef.current[1]) dispatch({ type: 'move', ...sample(event) })
    }, { signal })
    element.addEventListener('pointerup', event => {
      dispatch({ type: 'up', button: event.button, ...sample(event) })
    }, { signal })
    element.addEventListener('pointercancel', event => {
      dispatch({ type: 'interrupt', pointerId: event.pointerId })
    }, { signal })
    element.addEventListener('lostpointercapture', event => {
      // A later down may already have captured the same mouse pointer again.
      if (!stackRef.current[1] || element.hasPointerCapture(event.pointerId)) return
      dispatch({ type: 'interrupt', pointerId: event.pointerId })
    }, { signal })
    element.addEventListener('blur', interrupt, { signal })
    window.addEventListener('blur', interrupt, { signal })
    window.addEventListener('pagehide', interrupt, { signal })
    document.addEventListener('visibilitychange', () => {
      if (document.hidden || document.visibilityState === 'hidden') interrupt()
    }, { signal })
    document.addEventListener('pointerdown', event => {
      if (!element.contains(event.target as Node)) interrupt()
    }, { capture: true, signal })

    return () => {
      listeners.abort()
      observer.disconnect()
      interrupt()
      stage.current = null
    }
  }, [dispatch])

  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.defaultPrevented || event.nativeEvent.isComposing || event.keyCode === 229) return
    if (event.key === 'Escape') {
      if (event.repeat || !stackRef.current[1]) return
      dispatch({ type: 'interrupt' })
    } else {
      if (stackRef.current[0]?.kind !== 'viewing' || event.altKey || event.ctrlKey || event.metaKey) return
      const delta = panStep[event.key]
      if (delta && event.target === stage.current) dispatch({ type: 'pan', delta })
      else if (event.key === '0') dispatch({ type: 'reset', zoom: 'fit' })
      else if (event.key === '1') dispatch({ type: 'reset', zoom: 1 })
      else if (event.key === '+' || event.key === '=') dispatch({ type: 'zoom', steps: 1 })
      else if (event.key === '-') dispatch({ type: 'zoom', steps: -1 })
      else return
    }
    event.preventDefault()
    event.stopPropagation()
  }

  return { stack, dispatch, stageRef, keyDown }
}
