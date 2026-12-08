import { useEffect, useEffectEvent, useRef, type ReactNode } from 'react'
import type { DropTarget, Edge } from './layout.ts'
import './tab-drag.css'

type Drop = { target: DropTarget; mark: Edge | 'before' | 'after' | 'append'; element: HTMLElement }
type Drag = { source: HTMLButtonElement; id: number; pointer: number; startX: number; startY: number; started: boolean }

function edgeAt(rect: DOMRect, x: number, y: number): Edge | undefined {
  const band = (span: number) => Math.max(32, Math.min(72, span * 0.22))
  const dx = band(rect.width)
  const dy = band(rect.height)
  const edges: [Edge, number][] = [
    ['left', (x - rect.left) / dx], ['right', (rect.right - x) / dx],
    ['top', (y - rect.top) / dy], ['bottom', (rect.bottom - y) / dy],
  ]
  return edges.filter(([, distance]) => distance >= 0 && distance <= 1)
    .sort((a, b) => a[1] - b[1])[0]?.[0]
}

function dropAt(root: HTMLElement, drag: Drag, hit: Element | null, x: number, y: number): Drop | null {
  const leaf = hit?.closest<HTMLElement>('[data-reader-pane]')
  if (!hit || !leaf || !root.contains(leaf)) return null
  const pane = Number(leaf.dataset.readerPane)
  if (hit.closest('.reader-tab-bar')) {
    const frame = hit.closest<HTMLElement>('.reader-tab-item')
    if (frame) {
      const tab = Number(frame.dataset.tabId)
      if (tab === drag.id) return null
      const rect = frame.getBoundingClientRect()
      const mark = x < rect.left + rect.width / 2 ? 'before' : 'after'
      return { target: { kind: 'group', pane, [mark]: tab }, mark, element: frame }
    }
  } else {
    const body = hit.closest('.reader-main')
    if (!body) return null
    const edge = edgeAt(body.getBoundingClientRect(), x, y)
    if (edge) return { target: { kind: 'split', pane, edge }, mark: edge, element: leaf }
  }
  return { target: { kind: 'group', pane }, mark: 'append', element: leaf }
}

export function TabDragSurface({ children, allowed, move }: {
  children: ReactNode
  allowed: (tab: number, target: DropTarget) => boolean
  move: (tab: number, target: DropTarget) => void
}) {
  const surface = useRef<HTMLDivElement>(null)
  const canDrop = useEffectEvent(allowed)
  const commit = useEffectEvent(move)

  useEffect(() => {
    const root = surface.current!
    let drag: Drag | null = null
    let marked: HTMLElement | undefined
    let suppressClick = false
    let scrollFrame = 0
    let pointerX = 0
    let pointerY = 0

    function clearMark() {
      if (!marked) return
      delete marked.dataset.readerDrop
      delete marked.dataset.dropDenied
      marked = undefined
    }

    function preview() {
      scrollFrame = 0
      if (!drag) return
      let hit = document.elementFromPoint(pointerX, pointerY)
      // タブが横にあふれたときは、端にドラッグしたまま次の挿入先を表示する。
      const list = hit?.closest<HTMLElement>('.reader-tabs')
      if (list && root.contains(list) && list.scrollWidth > list.clientWidth) {
        const rect = list.getBoundingClientRect()
        const band = Math.min(28, rect.width / 3)
        const step = pointerX < rect.left + band ? -8 : pointerX > rect.right - band ? 8 : 0
        const previous = list.scrollLeft
        list.scrollLeft += step
        if (list.scrollLeft !== previous) {
          hit = document.elementFromPoint(pointerX, pointerY)
          scrollFrame = requestAnimationFrame(preview)
        }
      }
      const drop = dropAt(root, drag, hit, pointerX, pointerY)
      if (drop?.element !== marked) clearMark()
      if (drop) {
        marked = drop.element
        marked.dataset.readerDrop = drop.mark
        marked.toggleAttribute('data-drop-denied', !canDrop(drag.id, drop.target))
      }
    }

    function clear() {
      if (scrollFrame) cancelAnimationFrame(scrollFrame)
      scrollFrame = 0
      clearMark()
      const gesture = drag
      drag = null
      delete root.dataset.dragging
      if (gesture?.source.hasPointerCapture(gesture.pointer)) gesture.source.releasePointerCapture(gesture.pointer)
    }

    function down(event: PointerEvent) {
      if (drag || !event.isPrimary || event.button !== 0) return
      suppressClick = false
      const source = event.target instanceof Element && event.target.closest<HTMLButtonElement>('button[role="tab"]')
      if (!source) return
      const frame = source.closest<HTMLElement>('.reader-tab-item')
      if (!frame) return
      // ボタン自身で捕捉するため、しきい値未満なら通常のclickで選択できる。
      source.setPointerCapture(event.pointerId)
      drag = { source, id: Number(frame.dataset.tabId), pointer: event.pointerId,
        startX: event.clientX, startY: event.clientY, started: false }
    }

    function motion(event: PointerEvent) {
      if (!drag || drag.pointer !== event.pointerId) return
      if (!drag.started && Math.abs(event.clientX - drag.startX) + Math.abs(event.clientY - drag.startY) < 8) return
      drag.started = true
      suppressClick = true
      root.dataset.dragging = 'true'
      pointerX = event.clientX
      pointerY = event.clientY
      if (scrollFrame) cancelAnimationFrame(scrollFrame)
      preview()
    }

    function up(event: PointerEvent) {
      if (!drag || drag.pointer !== event.pointerId) return
      const { id, started } = drag
      const drop = started ? dropAt(root, drag, document.elementFromPoint(event.clientX, event.clientY), event.clientX, event.clientY) : null
      clear()
      if (drop && canDrop(id, drop.target)) {
        commit(id, drop.target)
        requestAnimationFrame(() => root.querySelector<HTMLElement>(`#reader-tab-${id}`)?.focus({ preventScroll: true }))
      }
    }

    function cancel() {
      if (!drag) return
      suppressClick = true
      clear()
    }
    function interrupted(event: PointerEvent) {
      if (event.pointerId === drag?.pointer) cancel()
    }
    function keydown(event: KeyboardEvent) {
      if (event.key === 'Escape' && drag) {
        event.preventDefault()
        cancel()
      }
    }
    function click(event: MouseEvent) {
      if (!suppressClick || event.detail === 0) return
      suppressClick = false
      event.preventDefault()
      event.stopPropagation()
    }
    const listeners = new AbortController()
    const { signal } = listeners
    root.addEventListener('pointerdown', down, { signal })
    root.addEventListener('pointermove', motion, { signal })
    root.addEventListener('pointerup', up, { signal })
    root.addEventListener('click', click, { signal, capture: true })
    window.addEventListener('pointercancel', interrupted, { signal, capture: true })
    window.addEventListener('lostpointercapture', interrupted, { signal, capture: true })
    window.addEventListener('keydown', keydown, { signal, capture: true })
    window.addEventListener('blur', cancel, { signal })
    return () => { listeners.abort(); clear() }
  }, [])

  return <div className="reader-drag-surface" ref={surface}>{children}</div>
}
