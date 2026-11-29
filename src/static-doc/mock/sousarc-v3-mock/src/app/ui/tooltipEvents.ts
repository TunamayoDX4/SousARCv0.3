import type { TooltipAlign, TooltipSide } from './tooltipPosition.ts'

export interface TooltipTarget {
  trigger: HTMLElement
  control: HTMLElement
  text: string
  side: TooltipSide
  align: TooltipAlign
}

export function readTooltipTarget(trigger: HTMLElement): TooltipTarget | null {
  const text = trigger.dataset.tooltip?.trim()
  if (!text) return null
  const side = trigger.dataset.tooltipSide
  return {
    trigger,
    control: trigger.matches('button, input, select, textarea, a[href], [tabindex]')
      ? trigger : trigger.querySelector<HTMLElement>('button, input, select, textarea, a[href], [tabindex]') ?? trigger,
    text,
    side: side === 'top' || side === 'left' || side === 'right' ? side : 'bottom',
    align: trigger.dataset.tooltipAlign === 'start' ? 'start' : 'center',
  }
}

function triggerAt(node: EventTarget | null): HTMLElement | null {
  return node instanceof Element ? node.closest<HTMLElement>('[data-tooltip]') : null
}

export function bindTooltipEvents(
  tooltipId: string,
  show: (target: TooltipTarget) => void,
  hide: () => void,
) {
  let active: HTMLElement | null = null
  let hovered: HTMLElement | null = null
  let focused: HTMLElement | null = null
  let suppressed: HTMLElement | null = null
  let openTimer: ReturnType<typeof setTimeout> | undefined
  let closeTimer: ReturnType<typeof setTimeout> | undefined

  function cancelTimers() {
    clearTimeout(openTimer)
    clearTimeout(closeTimer)
  }

  function close() {
    cancelTimers()
    active = null
    hide()
  }

  function dismiss() {
    suppressed = hovered ?? active ?? focused
    close()
  }

  function requestOpen(trigger: HTMLElement, immediate = false) {
    if (suppressed === trigger) return
    cancelTimers()
    if (active === trigger) return
    if (active) close()
    function open() {
      if (!trigger.isConnected || trigger.getClientRects().length === 0) return
      const target = readTooltipTarget(trigger)
      if (!target) return
      active = trigger
      show(target)
    }
    if (immediate) open()
    else openTimer = setTimeout(open, 300)
  }

  function requestClose() {
    clearTimeout(openTimer)
    clearTimeout(closeTimer)
    if (active && focused === active) return
    closeTimer = setTimeout(close, 100)
  }

  function inBubble(node: EventTarget | null) {
    return node instanceof Node && document.getElementById(tooltipId)?.contains(node)
  }

  function pointerOver(event: PointerEvent) {
    if (event.pointerType === 'touch') return
    if (inBubble(event.target)) {
      clearTimeout(closeTimer)
      hovered = active
      return
    }
    const trigger = triggerAt(event.target)
    if (!trigger || trigger === hovered) return
    hovered = trigger
    if (suppressed !== trigger) suppressed = null
    requestOpen(trigger)
  }

  function pointerOut(event: PointerEvent) {
    const trigger = triggerAt(event.target)
    if (trigger && event.relatedTarget instanceof Node && trigger.contains(event.relatedTarget)) return
    if (inBubble(event.target) && inBubble(event.relatedTarget)) return
    if (inBubble(event.relatedTarget)) return
    if (trigger || inBubble(event.target)) {
      hovered = null
      suppressed = null
      requestClose()
    }
  }

  function focusIn(event: FocusEvent) {
    const trigger = triggerAt(event.target)
    focused = trigger
    if (!trigger) return
    if (suppressed !== trigger) suppressed = null
    requestOpen(trigger, true)
  }

  function focusOut(event: FocusEvent) {
    const trigger = triggerAt(event.target)
    if (trigger && event.relatedTarget instanceof Node && trigger.contains(event.relatedTarget)) return
    focused = null
    if (suppressed === trigger && hovered !== trigger) suppressed = null
    if (!active || hovered !== active) requestClose()
  }

  function keyDown(event: KeyboardEvent) {
    if (event.key === 'Escape' || event.key === 'Enter' || event.key === ' ') dismiss()
  }

  function pointerDown(event: PointerEvent) {
    if (!inBubble(event.target)) dismiss()
  }

  // Delegation keeps button refs, keyboard handlers, and disabled behavior intact.
  document.addEventListener('pointerover', pointerOver, true)
  document.addEventListener('pointerout', pointerOut, true)
  document.addEventListener('focusin', focusIn, true)
  document.addEventListener('focusout', focusOut, true)
  document.addEventListener('keydown', keyDown, true)
  document.addEventListener('pointerdown', pointerDown, true)
  return {
    get activeTrigger() { return active },
    hide: close,
    dispose() {
      cancelTimers()
      document.removeEventListener('pointerover', pointerOver, true)
      document.removeEventListener('pointerout', pointerOut, true)
      document.removeEventListener('focusin', focusIn, true)
      document.removeEventListener('focusout', focusOut, true)
      document.removeEventListener('keydown', keyDown, true)
      document.removeEventListener('pointerdown', pointerDown, true)
    },
  }
}
