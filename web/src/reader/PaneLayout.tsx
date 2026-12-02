import { useLayoutEffect, useRef, type Dispatch, type SetStateAction, type CSSProperties, type ReactNode } from 'react'
import { canDrop, minimumSize, panes, splitBounds, type DropTarget, type Layout, type Metrics,
  type Pane, type Size, type Split } from './layout.ts'
import './pane-layout.css'

export type PaneGeometry = { size: Size; metrics: Metrics }

interface Props {
  geometry: PaneGeometry | undefined
  setGeometry: Dispatch<SetStateAction<PaneGeometry | undefined>>
  root: Layout
  active: number
  narrow: boolean
  label: (tab: number) => string
  select: (tab: number) => void
  resize: (split: number, ratio: number) => void
  renderPane: (pane: Pane, visible: boolean) => ReactNode
  surface: (children: ReactNode, allowed: (tab: number, target: DropTarget) => boolean) => ReactNode
}

interface Rect extends Size { left: number; top: number }
interface Divider {
  node: Split
  rect: Rect
  bounds: ReturnType<typeof splitBounds>
}

function place(root: Layout, rect: Rect, metrics: Metrics, leaves: Map<number, Rect>, dividers: Divider[]) {
  if (root.kind === 'pane') {
    leaves.set(root.id, rect)
    return
  }
  const bounds = splitBounds(root, rect, metrics)
  const { first, span } = bounds
  const horizontalAxis = root.axis === 'columns'
  const length = horizontalAxis ? 'width' : 'height'
  const start = horizontalAxis ? 'left' : 'top'
  const edge = rect[start] + first
  place(root.first, { ...rect, [length]: first }, metrics, leaves, dividers)
  dividers.push({ node: root, bounds, rect: { ...rect, [start]: edge, [length]: metrics.gap } })
  place(root.second, { ...rect, [start]: edge + metrics.gap, [length]: span - first }, metrics, leaves, dividers)
}

function PaneDivider({ divider, resize }: { divider: Divider; resize: Props['resize'] }) {
  const drag = useRef<{ id: number; first: number; origin: number } | null>(null)
  const { node, bounds, rect } = divider
  const columns = node.axis === 'columns'
  function adjust(first: number) {
    resize(node.id, Math.max(bounds.min, Math.min(first, bounds.max)) / bounds.span)
  }
  const percent = (value: number) => Math.round(100 * value / bounds.span)
  return <div className="reader-pane-divider" style={rect as CSSProperties} role="separator" tabIndex={0}
    aria-label={columns ? '左右の閲覧ペインの境界' : '上下の閲覧ペインの境界'}
    aria-orientation={columns ? 'vertical' : 'horizontal'}
    aria-controls={panes(node).map(pane => `reader-pane-${pane.id}`).join(' ')}
    aria-valuemin={percent(bounds.min)} aria-valuemax={percent(bounds.max)} aria-valuenow={percent(bounds.first)}
    onPointerDown={event => {
      if (!event.isPrimary || event.button !== 0) return
      event.preventDefault()
      event.currentTarget.focus({ preventScroll: true })
      event.currentTarget.setPointerCapture(event.pointerId)
      drag.current = { id: event.pointerId, first: bounds.first, origin: columns ? event.clientX : event.clientY }
    }}
    onPointerMove={event => {
      const start = drag.current
      if (start?.id === event.pointerId) adjust(start.first + (columns ? event.clientX : event.clientY) - start.origin)
    }}
    onLostPointerCapture={() => { drag.current = null }}
    onDoubleClick={() => adjust(bounds.span / 2)}
    onKeyDown={event => {
      const step = event.shiftKey ? 32 : 8
      if (event.key === (columns ? 'ArrowLeft' : 'ArrowUp')) adjust(bounds.first - step)
      else if (event.key === (columns ? 'ArrowRight' : 'ArrowDown')) adjust(bounds.first + step)
      else if (event.key === 'Home') adjust(bounds.min)
      else if (event.key === 'End') adjust(bounds.max)
      else return
      event.preventDefault()
    }} />
}

export function PaneLayout({ root, active, narrow, label, select, resize, renderPane, surface, geometry, setGeometry }: Props) {
  const frame = useRef<HTMLDivElement>(null)
  const textMeasure = useRef<HTMLSpanElement>(null)
  const all = panes(root)
  const foreground = all.find(pane => pane.active === active)!
  const paneIds = all.map(pane => pane.id).join(',')

  useLayoutEffect(() => {
    const area = frame.current!
    const measure = textMeasure.current!
    const bars = Array.from(area.querySelectorAll<HTMLElement>('.reader-tab-bar'))
    function readGeometry() {
      const size = area.getBoundingClientRect()
      const body = area.querySelector<HTMLElement>('[data-reader-pane]:not([hidden]) .reader-panel:not([hidden]) > .reader-main')
      if (!size.width || !size.height || !body) return
      const padding = getComputedStyle(body)
      const text = measure.getBoundingClientRect()
      const gutter = body.offsetWidth - body.clientWidth
      const width = text.width + parseFloat(padding.paddingLeft) + parseFloat(padding.paddingRight) + gutter
      const barHeight = Math.max(0, ...bars.map(bar => bar.getBoundingClientRect().height))
      const height = text.height + parseFloat(padding.paddingTop) + parseFloat(padding.paddingBottom) + barHeight
      const gap = parseFloat(getComputedStyle(area).columnGap)
      setGeometry(previous => {
        if (previous?.size.width === size.width && previous.size.height === size.height &&
          previous.metrics.leaf.width === width && previous.metrics.leaf.height === height && previous.metrics.gap === gap) return previous
        return { size: { width: size.width, height: size.height }, metrics: { leaf: { width, height }, gap } }
      })
    }
    const observer = new ResizeObserver(readGeometry)
    for (const element of [area, measure, ...bars]) observer.observe(element)
    readGeometry()
    return () => observer.disconnect()
  }, [paneIds, setGeometry])

  const leaves = new Map<number, Rect>()
  const dividers: Divider[] = []
  const min = geometry && minimumSize(root, geometry.metrics)
  const compact = narrow || !geometry || !min || min.width > geometry.size.width || min.height > geometry.size.height
  if (!compact) place(root, { ...geometry.size, left: 0, top: 0 }, geometry.metrics, leaves, dividers)

  // 切替欄の高さで単一表示と分割表示が交互に切り替わらないよう、全体を計測する。
  return <div className="reader-pane-frame" ref={frame}>
    <span className="reader-pane-measure" ref={textMeasure} aria-hidden="true" />
    {compact && all.length > 1 && <label className="reader-pane-picker">
      表示ペイン
      <select value={foreground.id} onChange={event => {
        const pane = all.find(item => item.id === Number(event.target.value))
        if (pane) select(pane.active)
      }}>
        {all.map((pane, index) => <option key={pane.id} value={pane.id}>{index + 1} · {label(pane.active)}</option>)}
      </select>
    </label>}
    {surface(<div className="reader-pane-canvas">
      {all.map(pane => {
        const selected = pane.id === foreground.id
        const visible = !compact || selected
        function activate(target: EventTarget) {
          if (!selected && target instanceof Element && !target.closest('.reader-tab-bar')) select(pane.active)
        }
        return <div key={pane.id} className="reader-layout-pane" id={`reader-pane-${pane.id}`}
          data-reader-pane={pane.id} data-foreground={selected} hidden={!visible}
          style={compact ? { inset: 0 } : leaves.get(pane.id) as CSSProperties}
          onPointerDownCapture={event => { if (event.isPrimary && event.button === 0) activate(event.target) }}
          onFocusCapture={event => {
            if (!(event.relatedTarget instanceof Element && event.relatedTarget.closest('[role="menu"], dialog'))) activate(event.target)
          }}>
          {renderPane(pane, visible)}
        </div>
      })}
      {dividers.map(divider => <PaneDivider key={divider.node.id} divider={divider} resize={resize} />)}
    </div>, (tab, target) => !!geometry && canDrop(root, tab, target, geometry.size, geometry.metrics))}
  </div>
}
