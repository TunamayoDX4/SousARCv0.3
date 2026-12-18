import type { Point, ViewerAction, ViewerStack, Viewing } from './viewerState'

type PointerAction = Extract<ViewerAction, { type: 'down' | 'move' | 'up' }>

const centre = { x: 0, y: 0 }
const zoomStep = 1.25
const dragThreshold = 4

function fitZoom({ natural, viewport }: Viewing) {
  if (!natural.width || !viewport.width || !viewport.height) return 1
  return Math.min(viewport.width / natural.width, viewport.height / natural.height)
}

export function scale(view: Viewing): number {
  return view.zoom === 'fit' ? fitZoom(view) : view.zoom
}

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value))
}

function constrain(view: Viewing): Viewing {
  const zoom = scale(view)
  const x = (view.natural.width * zoom - view.viewport.width) / 2
  const y = (view.natural.height * zoom - view.viewport.height) / 2
  return { ...view, offset: {
    x: x > 0 ? clamp(view.offset.x, -x, x) : 0,
    y: y > 0 ? clamp(view.offset.y, -y, y) : 0,
  } }
}

function zoomBy(view: Viewing, steps: number, anchor: Point = centre): Viewing {
  if (!view.natural.width) return view
  const current = scale(view)
  const fit = fitZoom(view)
  const lower = Math.min(current, Math.min(1, fit) / 8)
  const upper = Math.max(current, Math.max(1, fit) * 8)
  const zoom = clamp(current * zoomStep ** steps, lower, upper)
  const ratio = zoom / current
  return constrain({ ...view, zoom, offset: {
    x: anchor.x - (anchor.x - view.offset.x) * ratio,
    y: anchor.y - (anchor.y - view.offset.y) * ratio,
  } })
}

function pan(view: Viewing, delta: Point): Viewing {
  return constrain({ ...view, offset: { x: view.offset.x + delta.x, y: view.offset.y + delta.y } })
}

function reset(view: Viewing, zoom: 1 | 'fit'): Viewing {
  return { ...view, zoom, offset: centre }
}

function heldAlone(button: number, buttons: number): button is 0 | 1 | 2 {
  return (button === 0 && buttons === 1)
    || (button === 1 && buttons === 4)
    || (button === 2 && buttons === 2)
}

function trackPointer(stack: ViewerStack, action: PointerAction): ViewerStack {
  const [view, active] = stack
  if (view?.kind !== 'viewing') return stack
  const { pointerId, point, buttons } = action
  if (action.type === 'down') {
    const { button } = action
    if (!heldAlone(button, buttons)) return active ? [view] : stack
    return [view, { kind: 'pressed', pointerId, button, start: point }]
  }
  if (!active || pointerId !== active.pointerId) return stack

  const button = active.kind === 'pressed' ? active.button : 0
  const valid = action.type === 'move' ? heldAlone(button, buttons) : action.button === button && buttons === 0
  if (!valid) return [view]

  const from = active.kind === 'pressed' ? active.start : active.previous
  const delta = { x: point.x - from.x, y: point.y - from.y }
  if (active.kind === 'pressed' && Math.hypot(delta.x, delta.y) < dragThreshold) {
    if (action.type === 'move') return stack
    if (button === 1) return [reset(view, 'fit')]
    return [zoomBy(view, button === 0 ? 1 : -1, point)]
  }
  if (button !== 0) return [view]
  const moved = pan(view, delta)
  return action.type === 'up' ? [moved] : [moved, { kind: 'panning', pointerId, previous: point }]
}

export function transition(stack: ViewerStack, action: ViewerAction): ViewerStack {
  if (action.type === 'down' || action.type === 'move' || action.type === 'up') return trackPointer(stack, action)

  const [view, active] = stack
  if (!view) return action.type === 'open' ? [{ kind: 'loading', viewport: { width: 0, height: 0 } }] : stack
  if (action.type === 'close' || action.type === 'error') return []
  if (action.type === 'resize') {
    const { viewport } = action
    if (viewport.width === view.viewport.width && viewport.height === view.viewport.height) return stack
    return view.kind === 'loading' ? [{ ...view, viewport }] : [constrain({ ...view, viewport })]
  }
  if (view.kind === 'loading') {
    if (action.type !== 'loaded') return stack
    return [{ kind: 'viewing', natural: action.natural, viewport: view.viewport, zoom: 'fit', offset: centre }]
  }

  switch (action.type) {
    case 'interrupt':
      if (!active || (action.pointerId !== undefined && action.pointerId !== active.pointerId)) return stack
      return [view]
    case 'pan':
      return [pan(view, action.delta)]
    case 'zoom':
      return [zoomBy(view, action.steps, action.anchor)]
    case 'reset':
      return [reset(view, action.zoom)]
    default:
      return stack
  }
}
