import { useCallback, useId, useLayoutEffect, useRef, useState, type KeyboardEventHandler, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import { ignoresKeytipEvent } from './toolbarKeytipKeys.ts'
import './toolbarHint.css'

export function ToolbarKeytip({ keys }: { keys?: readonly string[] }) {
  if (!keys?.length) return null
  return <span className="richtext-keytip" aria-hidden="true">{keys.join(' / ')}</span>
}

export function ToolbarHint({ hint, keys, children }: { hint: string; keys?: readonly string[]; children: ReactNode }) {
  return <span className="richtext-hint-target" data-toolbar-hint={hint}>
    {children}
    <ToolbarKeytip keys={keys} />
  </span>
}

export function ToolbarKeytipPicker({ id, anchor, label, options, index, onChoose }: {
  id: string; anchor: HTMLSelectElement; label: string; options: readonly { label: string; disabled: boolean }[];
  index: number; onChoose: (index: number) => void
}) {
  const listbox = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const element = listbox.current!
    const document = anchor.ownerDocument
    const window = document.defaultView!
    function position() {
      const { left, bottom, top } = anchor.getBoundingClientRect()
      const { clientWidth, clientHeight } = document.documentElement
      const margin = 4
      element.style.left = Math.max(margin, Math.min(left, clientWidth - element.offsetWidth - margin)) + 'px'
      const below = bottom + element.offsetHeight <= clientHeight - margin
      element.style.top = Math.max(margin, below ? bottom : top - element.offsetHeight) + 'px'
    }
    position()
    element.focus({ preventScroll: true })
    window.addEventListener('resize', position)
    document.addEventListener('scroll', position, true)
    return () => {
      window.removeEventListener('resize', position)
      document.removeEventListener('scroll', position, true)
    }
  }, [anchor])
  useLayoutEffect(() => {
    const container = listbox.current!
    const option = container.children[index]
    if (!option) return
    const viewport = container.getBoundingClientRect()
    const { top, bottom } = option.getBoundingClientRect()
    if (top < viewport.top) container.scrollTop -= viewport.top - top
    else if (bottom > viewport.bottom) container.scrollTop += bottom - viewport.bottom
  }, [index])

  return <div id={id} ref={listbox} className="richtext-keytip-picker" role="listbox" aria-label={label}
    tabIndex={-1} aria-activedescendant={`${id}-${index}`}>
    {options.map((option, i) => <div key={option.label} id={`${id}-${i}`} role="option" aria-selected={i === index}
      aria-disabled={option.disabled || undefined} onMouseDown={event => event.preventDefault()}
      onClick={() => { if (!option.disabled) onChoose(i) }}>{option.label}</div>)}
  </div>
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

export function ToolbarHints({ tools, tabId, suspended, onKeyDown, children }: {
  tools: RefObject<HTMLDivElement | null>; tabId: string; suspended: boolean;
  onKeyDown: KeyboardEventHandler<HTMLDivElement>; children: ReactNode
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
    const scope = tools.current?.closest<HTMLElement>('.richtext-editor') ?? tools.current
    function escape(event: KeyboardEvent) {
      if (event.key === 'Escape' && !ignoresKeytipEvent(event)) dismiss()
    }
    scope?.addEventListener('keydown', escape, true)
    return () => {
      cancelTimer()
      scope?.removeEventListener('keydown', escape, true)
    }
  }, [tabId, tools, suspended, dismiss])

  return <div ref={tools} className="richtext-tools" onKeyDown={onKeyDown}
    onPointerOver={event => {
      if (suspended || event.pointerType === 'touch') return
      const target = hintTarget(event.target)
      if (!target || target === hintTarget(event.relatedTarget)) return
      cancelTimer()
      if (target === focused.current) setAnchor(target)
      else timer.current = window.setTimeout(() => setAnchor(target), 1000)
    }}
    onPointerOut={event => {
      if (suspended || event.pointerType === 'touch' || hintTarget(event.target) === hintTarget(event.relatedTarget)) return
      if (event.relatedTarget instanceof Element && event.relatedTarget.id === id) return
      cancelTimer()
      timer.current = window.setTimeout(restoreFocusHint, 200)
    }}
    onFocus={event => {
      if (suspended) return
      cancelTimer()
      focused.current = hintTarget(event.target)
      setAnchor(focused.current)
    }}
    onBlur={dismiss} onPointerDownCapture={dismiss} onClickCapture={dismiss}>
    {children}
    {!suspended && anchor && <HintBubble anchor={anchor} id={id} dismiss={dismiss} onEnter={cancelTimer} onLeave={restoreFocusHint} />}
  </div>
}
