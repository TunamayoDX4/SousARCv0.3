import { Fragment, useEffect, useId, useRef, useState } from 'react'
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode } from 'react'
import { resizeAdjacentPanes } from './splitSizing.ts'
import type { AdjacentPaneSizes, SplitDirection, SplitSize } from './splitSizing.ts'
import '../../style/SplitLayout.css'

export interface SplitPane {
  id: string
  label: string
  content: ReactNode
  initialSize?: SplitSize
  minSizeRem?: number
  hidden?: boolean
}

interface SplitLayoutProps {
  panes: readonly SplitPane[]
  direction?: SplitDirection
  className?: string
}

interface ResizeGesture {
  pointerId: number
  origin: number
  divider: HTMLDivElement
  before: SplitPane
  after: SplitPane
  sizes: AdjacentPaneSizes
  fixedSizes: Record<string, SplitSize>
}

const flexible: SplitSize = { type: 'flex', weight: 1 }

/** A layout owns its sizes; nested layouts independently own their own axes and gestures. */
function SplitLayout({ panes, direction = 'columns', className = '' }: SplitLayoutProps) {
  const layoutId = useId()
  const container = useRef<HTMLDivElement>(null)
  const elements = useRef(new Map<string, HTMLDivElement>())
  const gesture = useRef<ResizeGesture | null>(null)
  const [sizes, setSizes] = useState<Record<string, SplitSize>>({})
  const [measured, setMeasured] = useState({ pixels: {} as Record<string, number>, rem: 18 })
  const visible = panes.filter((pane) => !pane.hidden)
  const paneIds = panes.map((pane) => pane.id).join('\n')
  const visibleIds = visible.map((pane) => pane.id).join('\n')
  const axis = direction === 'columns' ? 'width' : 'height'
  const available = Object.values(measured.pixels).reduce((sum, pixels) => sum + pixels, 0)

  function paneSize(pane: SplitPane) {
    return sizes[pane.id] ?? pane.initialSize ?? flexible
  }

  function minimum(pane: SplitPane, pixels: number, rem: number) {
    return Math.min((pane.minSizeRem ?? 4) * rem, pixels / Math.max(visible.length, 1))
  }

  useEffect(() => {
    const root = container.current!
    function measure() {
      const pixels: Record<string, number> = {}
      for (const id of visibleIds.split('\n')) {
        const element = elements.current.get(id)
        if (element) pixels[id] = element.getBoundingClientRect()[axis]
      }
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize)
      setMeasured({ pixels, rem })
    }
    const observer = new ResizeObserver(measure)
    observer.observe(root)
    for (const element of elements.current.values()) observer.observe(element)
    measure()
    return () => { observer.disconnect() }
  }, [axis, paneIds, visibleIds])

  // Visibility or axis changes end a gesture, while the pane contents stay mounted.
  useEffect(() => {
    const root = container.current
    return () => {
      root?.removeAttribute('data-resizing')
      const current = gesture.current
      gesture.current = null
      if (current?.divider.hasPointerCapture(current.pointerId)) {
        current.divider.releasePointerCapture(current.pointerId)
      }
    }
  }, [direction, visibleIds])

  function measurePair(before: SplitPane, after: SplitPane): Pick<ResizeGesture, 'sizes' | 'fixedSizes'> {
    const pixels = new Map(visible.map((pane) => [
      pane.id, elements.current.get(pane.id)!.getBoundingClientRect()[axis],
    ]))
    const total = [...pixels.values()].reduce((sum, size) => sum + size, 0)
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize)
    const fixedSizes = Object.fromEntries(visible.filter((pane) => paneSize(pane).type === 'fixed')
      .map((pane) => [pane.id, { type: 'fixed' as const, basis: pixels.get(pane.id)! }]))
    return {
      sizes: {
        before: paneSize(before), after: paneSize(after),
        beforePixels: pixels.get(before.id)!, afterPixels: pixels.get(after.id)!,
        beforeMinimum: minimum(before, total, rem), afterMinimum: minimum(after, total, rem),
      },
      fixedSizes,
    }
  }

  function resize(before: SplitPane, after: SplitPane,
    snapshot: Pick<ResizeGesture, 'sizes' | 'fixedSizes'>, delta: number) {
    const [nextBefore, nextAfter] = resizeAdjacentPanes(snapshot.sizes, delta)
    setSizes((previous) => ({
      ...previous, ...snapshot.fixedSizes, [before.id]: nextBefore, [after.id]: nextAfter,
    }))
  }

  function resetPair(before: SplitPane, after: SplitPane) {
    setSizes((previous) => {
      const next = { ...previous }
      delete next[before.id]
      delete next[after.id]
      return next
    })
  }

  function startResize(event: PointerEvent<HTMLDivElement>, before: SplitPane, after: SplitPane) {
    if (event.button !== 0 || !event.isPrimary || gesture.current) return
    event.preventDefault()
    event.stopPropagation()
    event.currentTarget.focus({ preventScroll: true })
    event.currentTarget.setPointerCapture(event.pointerId)
    gesture.current = {
      pointerId: event.pointerId,
      origin: direction === 'columns' ? event.clientX : event.clientY,
      divider: event.currentTarget, before, after, ...measurePair(before, after),
    }
    container.current!.setAttribute('data-resizing', direction)
  }

  function moveResize(event: PointerEvent<HTMLDivElement>) {
    const current = gesture.current
    if (!current || current.pointerId !== event.pointerId) return
    event.preventDefault()
    event.stopPropagation()
    resize(current.before, current.after, current,
      (direction === 'columns' ? event.clientX : event.clientY) - current.origin)
  }

  function finishResize(event: PointerEvent<HTMLDivElement>) {
    const current = gesture.current
    if (!current || current.pointerId !== event.pointerId) return
    event.stopPropagation()
    gesture.current = null
    container.current?.removeAttribute('data-resizing')
    if (current.divider.hasPointerCapture(current.pointerId)) {
      current.divider.releasePointerCapture(current.pointerId)
    }
  }

  function resizeWithKeyboard(event: KeyboardEvent<HTMLDivElement>, before: SplitPane, after: SplitPane) {
    const decreasing = direction === 'columns' ? 'ArrowLeft' : 'ArrowUp'
    const increasing = direction === 'columns' ? 'ArrowRight' : 'ArrowDown'
    if (![decreasing, increasing, 'Home', 'End'].includes(event.key)) return
    event.preventDefault()
    event.stopPropagation()
    const snapshot = measurePair(before, after)
    const step = event.shiftKey ? 32 : 8
    const delta = event.key === 'Home'
      ? snapshot.sizes.beforeMinimum - snapshot.sizes.beforePixels
      : event.key === 'End'
        ? snapshot.sizes.afterPixels - snapshot.sizes.afterMinimum
        : event.key === increasing ? step : -step
    resize(before, after, snapshot, delta)
  }

  return (
    <div ref={container} className={`split-layout ${className}`.trim()} data-direction={direction}
      style={{ '--split-pane-count': Math.max(visible.length, 1),
        '--split-divider-count': Math.max(visible.length - 1, 0) } as CSSProperties}>
      {panes.map((pane) => {
        const size = paneSize(pane)
        const next = visible[visible.indexOf(pane) + 1]
        const beforePixels = measured.pixels[pane.id] ?? 0
        const afterPixels = next ? measured.pixels[next.id] ?? 0 : 0
        const pairPixels = beforePixels + afterPixels
        const percent = (pixels: number) => pairPixels > 0 ? Math.round(pixels / pairPixels * 100) : 0
        return (
          <Fragment key={pane.id}>
            <div id={`${layoutId}-${pane.id}`} className="split-pane" data-pane-id={pane.id}
              hidden={pane.hidden} ref={(element) => {
                if (element) elements.current.set(pane.id, element)
                else elements.current.delete(pane.id)
              }}
              style={{ flexGrow: size.type === 'flex' ? size.weight : 0,
                flexBasis: size.type === 'fixed' ? size.basis : 0,
                '--split-pane-min-size': `${pane.minSizeRem ?? 4}rem` } as CSSProperties}>
              {pane.content}
            </div>
            {!pane.hidden && next && (
              <div className="pane-separator" role="separator" tabIndex={0}
                aria-label={`${pane.label}と${next.label}の境界`}
                aria-orientation={direction === 'columns' ? 'vertical' : 'horizontal'}
                aria-controls={`${layoutId}-${pane.id} ${layoutId}-${next.id}`}
                aria-valuemin={percent(minimum(pane, available, measured.rem))}
                aria-valuemax={percent(pairPixels - minimum(next, available, measured.rem))}
                aria-valuenow={percent(beforePixels)}
                aria-valuetext={`${pane.label} ${Math.round(beforePixels)}px、${next.label} ${Math.round(afterPixels)}px`}
                onPointerDown={(event) => startResize(event, pane, next)}
                onPointerMove={moveResize} onPointerUp={finishResize}
                onPointerCancel={finishResize} onLostPointerCapture={finishResize}
                onDoubleClick={(event) => {
                  if (event.button !== 0) return
                  event.preventDefault()
                  event.stopPropagation()
                  resetPair(pane, next)
                }}
                onKeyDown={(event) => resizeWithKeyboard(event, pane, next)} />
            )}
          </Fragment>
        )
      })}
    </div>
  )
}

export default SplitLayout
