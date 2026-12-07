import { useCallback, useId, useLayoutEffect, useRef, useState, type KeyboardEventHandler, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import './toolbarHint.css'

export function ToolbarHint({ hint, children }: { hint: string; children: ReactNode }) {
  return <span className="richtext-hint-target" data-toolbar-hint={hint}>{children}</span>
}

function hintTarget(node: EventTarget | null) {
  return node instanceof Element ? node.closest<HTMLElement>('[data-toolbar-hint]') : null
}

function HintBubble({ anchor, id, dismiss, onEnter, onLeave }: {
  anchor: HTMLElement; id: string; dismiss: () => void; onEnter: () => void; onLeave: () => void
}) {
  const bubble = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const tip = bubble.current!
    const control = anchor.querySelector('button, select')!
    const strip = anchor.closest('.richtext-strip')
    const ribbon = anchor.closest('.richtext-tools')!
    function position() {
      const rect = control.getBoundingClientRect()
      const viewport = strip?.getBoundingClientRect()
      const { clientWidth, clientHeight } = document.documentElement
      if (!rect.width || rect.bottom <= 0 || rect.top >= clientHeight || rect.right <= 0 || rect.left >= clientWidth ||
        (viewport && (rect.right <= viewport.left || rect.left >= viewport.right))) {
        dismiss()
        return
      }
      const margin = 4
      const left = Math.min(rect.left + (rect.width - tip.offsetWidth) / 2, clientWidth - tip.offsetWidth - margin)
      const bar = ribbon.getBoundingClientRect()
      const below = bar.bottom + tip.offsetHeight <= clientHeight - margin
      const top = below ? bar.bottom : bar.top - tip.offsetHeight
      tip.style.pointerEvents = !below && top < margin ? 'none' : ''
      tip.style.left = Math.max(margin, left) + 'px'
      tip.style.top = Math.max(margin, top) + 'px'
    }
    const previous = control.getAttribute('aria-describedby')
    control.setAttribute('aria-describedby', [previous, id].filter(Boolean).join(' '))
    position()
    const observer = new IntersectionObserver(([entry]) => { if (!entry.isIntersecting) dismiss() })
    observer.observe(control)
    window.addEventListener('resize', position)
    document.addEventListener('scroll', position, true)
    return () => {
      if (previous) control.setAttribute('aria-describedby', previous)
      else control.removeAttribute('aria-describedby')
      window.removeEventListener('resize', position)
      document.removeEventListener('scroll', position, true)
      observer.disconnect()
    }
  }, [anchor, id, dismiss])
  return createPortal(<div id={id} ref={bubble} className="richtext-hint-bubble" role="tooltip"
    onPointerEnter={onEnter} onPointerLeave={onLeave}>
    {anchor.dataset.toolbarHint}
  </div>, anchor.closest('dialog') ?? anchor.ownerDocument.body)
}

export function ToolbarHints({ tabId, onKeyDown, children }: {
  tabId: string; onKeyDown: KeyboardEventHandler<HTMLDivElement>; children: ReactNode
}) {
  const id = useId()
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const timer = useRef<number | undefined>(undefined)
  const focused = useRef<HTMLElement | null>(null)

  function cancelTimer() { window.clearTimeout(timer.current) }
  const dismiss = useCallback(() => {
    window.clearTimeout(timer.current)
    focused.current = null
    setAnchor(null)
  }, [])
  function restoreFocusHint() {
    cancelTimer()
    setAnchor(focused.current)
  }

  useLayoutEffect(() => {
    dismiss()
    function escape(event: KeyboardEvent) {
      if (event.key === 'Escape' && !event.isComposing) dismiss()
    }
    document.addEventListener('keydown', escape, true)
    return () => {
      cancelTimer()
      document.removeEventListener('keydown', escape, true)
    }
  }, [tabId, dismiss])

  return <div className="richtext-tools" onKeyDown={onKeyDown}
    onPointerOver={event => {
      if (event.pointerType === 'touch') return
      const target = hintTarget(event.target)
      if (!target || target === hintTarget(event.relatedTarget)) return
      cancelTimer()
      if (target === focused.current) setAnchor(target)
      else timer.current = window.setTimeout(() => setAnchor(target), 1000)
    }}
    onPointerOut={event => {
      if (event.pointerType === 'touch' || hintTarget(event.target) === hintTarget(event.relatedTarget)) return
      if (event.relatedTarget instanceof Element && event.relatedTarget.id === id) return
      cancelTimer()
      timer.current = window.setTimeout(restoreFocusHint, 200)
    }}
    onFocus={event => {
      cancelTimer()
      focused.current = hintTarget(event.target)
      setAnchor(focused.current)
    }}
    onBlur={dismiss} onPointerDownCapture={dismiss} onClickCapture={dismiss}>
    {children}
    {anchor && <HintBubble anchor={anchor} id={id} dismiss={dismiss} onEnter={cancelTimer} onLeave={restoreFocusHint} />}
  </div>
}
