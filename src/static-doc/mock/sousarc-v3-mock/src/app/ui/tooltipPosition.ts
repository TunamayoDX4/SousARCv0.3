export type TooltipSide = 'top' | 'bottom' | 'left' | 'right'
export type TooltipAlign = 'center' | 'start'

export interface TooltipPosition {
  x: number
  y: number
  side: TooltipSide
  arrowX: number
  arrowY: number
}

const opposite: Record<TooltipSide, TooltipSide> = {
  top: 'bottom', bottom: 'top', left: 'right', right: 'left',
}

function clamp(value: number, min: number, max: number) {
  return Math.max(min, Math.min(value, Math.max(min, max)))
}

// Intersect the anchor with its scroll containers, including the tall row-span
// controls in the document tree. A portal must not follow a clipped-away anchor.
export function visibleTooltipAnchor(element: HTMLElement): DOMRect | null {
  if (!element.isConnected || element.getClientRects().length === 0) return null
  if (getComputedStyle(element).visibility !== 'visible') return null
  const rect = element.getBoundingClientRect()
  let left = Math.max(0, rect.left)
  let right = Math.min(document.documentElement.clientWidth, rect.right)
  let top = Math.max(0, rect.top)
  let bottom = Math.min(window.innerHeight, rect.bottom)
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    const style = getComputedStyle(parent)
    const bounds = parent.getBoundingClientRect()
    if (/auto|scroll|hidden|clip/.test(style.overflowX)) {
      left = Math.max(left, bounds.left)
      right = Math.min(right, bounds.right)
    }
    if (/auto|scroll|hidden|clip/.test(style.overflowY)) {
      top = Math.max(top, bounds.top)
      bottom = Math.min(bottom, bounds.bottom)
    }
  }
  return right > left && bottom > top ? new DOMRect(left, top, right - left, bottom - top) : null
}

export function positionTooltip(
  anchor: DOMRect,
  size: { width: number; height: number },
  viewport: { width: number; height: number },
  preferred: TooltipSide,
  align: TooltipAlign,
): TooltipPosition {
  const edge = 8
  const gap = 8
  const space = {
    top: anchor.top - edge,
    bottom: viewport.height - anchor.bottom - edge,
    left: anchor.left - edge,
    right: viewport.width - anchor.right - edge,
  }
  const needed = (preferred === 'top' || preferred === 'bottom' ? size.height : size.width) + gap
  const side = space[preferred] < needed && space[opposite[preferred]] > space[preferred]
    ? opposite[preferred] : preferred
  const vertical = side === 'top' || side === 'bottom'
  const anchorX = anchor.left + (align === 'start' ? Math.min(anchor.width, size.width) / 2 : anchor.width / 2)
  const anchorY = anchor.top + (align === 'start' ? Math.min(anchor.height, size.height) / 2 : anchor.height / 2)
  const x = clamp(vertical
    ? align === 'start' ? anchor.left : anchorX - size.width / 2
    : side === 'left' ? anchor.left - size.width - gap : anchor.right + gap,
  edge, viewport.width - size.width - edge)
  const y = clamp(vertical
    ? side === 'top' ? anchor.top - size.height - gap : anchor.bottom + gap
    : align === 'start' ? anchor.top : anchorY - size.height / 2,
  edge, viewport.height - size.height - edge)
  return {
    x, y, side,
    arrowX: clamp(anchorX - x, 10, size.width - 10),
    arrowY: clamp(anchorY - y, 10, size.height - 10),
  }
}
