import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { CSSProperties } from 'react'
import { createPortal } from 'react-dom'
import { bindTooltipEvents, readTooltipTarget } from './tooltipEvents.ts'
import type { TooltipTarget } from './tooltipEvents.ts'
import { positionTooltip, visibleTooltipAnchor } from './tooltipPosition.ts'
import type { TooltipPosition } from './tooltipPosition.ts'
import '../../style/Tooltip.css'

function TooltipLayer() {
  const id = useId()
  const bubble = useRef<HTMLDivElement>(null)
  const events = useRef<ReturnType<typeof bindTooltipEvents> | null>(null)
  const [target, setTarget] = useState<TooltipTarget | null>(null)
  const [position, setPosition] = useState<(TooltipPosition & { trigger: HTMLElement }) | null>(null)

  useEffect(() => {
    const controller = bindTooltipEvents(id, setTarget, () => setTarget(null))
    events.current = controller
    return () => {
      controller.dispose()
      events.current = null
    }
  }, [id])

  useLayoutEffect(() => {
    if (!target || !bubble.current) return
    const element = bubble.current
    const { control, trigger, side, align } = target
    const describedBy = new Set((control.getAttribute('aria-describedby') ?? '').split(/\s+/).filter(Boolean))
    describedBy.add(id)
    control.setAttribute('aria-describedby', [...describedBy].join(' '))
    let frame = 0

    function update() {
      frame = 0
      const anchor = visibleTooltipAnchor(control)
      if (!anchor) {
        events.current?.hide()
        return
      }
      const next = positionTooltip(anchor, element.getBoundingClientRect(), {
        width: document.documentElement.clientWidth, height: window.innerHeight,
      }, side, align)
      setPosition((previous) => previous?.trigger === trigger && previous.x === next.x && previous.y === next.y
        && previous.side === next.side && previous.arrowX === next.arrowX && previous.arrowY === next.arrowY
        ? previous : { ...next, trigger })
    }

    function scheduleUpdate() {
      if (!frame) frame = requestAnimationFrame(update)
    }

    const resize = new ResizeObserver(scheduleUpdate)
    resize.observe(control)
    resize.observe(element)
    const mutations = new MutationObserver((records) => {
      if (records.every((record) => element.contains(record.target))) return
      if (events.current?.activeTrigger !== trigger) return
      const next = readTooltipTarget(trigger)
      if (!next) events.current.hide()
      else setTarget((previous) => previous?.trigger === next.trigger && previous.control === next.control
        && previous.text === next.text && previous.side === next.side && previous.align === next.align ? previous : next)
      scheduleUpdate()
    })
    mutations.observe(document.body, {
      subtree: true, childList: true, attributes: true,
      attributeFilter: ['hidden', 'class', 'style', 'data-tooltip', 'data-tooltip-side', 'data-tooltip-align'],
    })
    window.addEventListener('resize', scheduleUpdate)
    document.addEventListener('scroll', scheduleUpdate, true)
    update()

    return () => {
      cancelAnimationFrame(frame)
      resize.disconnect()
      mutations.disconnect()
      window.removeEventListener('resize', scheduleUpdate)
      document.removeEventListener('scroll', scheduleUpdate, true)
      // Remove only our token, preserving descriptions managed by the caller.
      const remaining = (control.getAttribute('aria-describedby') ?? '').split(/\s+/).filter((token) => token && token !== id)
      if (remaining.length) control.setAttribute('aria-describedby', remaining.join(' '))
      else control.removeAttribute('aria-describedby')
    }
  }, [id, target])

  const visible = target !== null && position?.trigger === target.trigger
  return createPortal(
    <div ref={bubble} id={id} className="app-tooltip" role="tooltip" aria-hidden={!visible}
      data-open={visible} data-side={position?.side ?? 'bottom'}
      style={{
        left: position?.x ?? 0, top: position?.y ?? 0,
        '--tooltip-arrow-x': `${position?.arrowX ?? 10}px`,
        '--tooltip-arrow-y': `${position?.arrowY ?? 10}px`,
      } as CSSProperties}>
      <div className="app-tooltip-content">{target?.text ?? ''}</div>
    </div>, document.body,
  )
}

export default TooltipLayer
