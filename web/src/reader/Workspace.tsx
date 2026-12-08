import { useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from 'react'

const narrowScreen = window.matchMedia('(max-width: 48rem)')
function subscribeToWidth(change: () => void) {
  narrowScreen.addEventListener('change', change)
  return () => narrowScreen.removeEventListener('change', change)
}
export function useNarrowScreen() {
  return useSyncExternalStore(subscribeToWidth, () => narrowScreen.matches)
}

export function Workspace({ nav, children, open, narrow }: {
  nav: ReactNode; children: ReactNode; open: boolean; narrow: boolean
}) {
  const workspace = useRef<HTMLDivElement>(null)
  const navigation = useRef<HTMLElement>(null)
  const divider = useRef<HTMLDivElement>(null)
  const drag = useRef<{ pointer: number; x: number; width: number } | null>(null)
  const [width, setWidth] = useState<number | null>(null)
  const [bounds, setBounds] = useState({ min: 144, max: 800, current: 288 })
  const adjustable = open && !narrow
  useLayoutEffect(() => {
    if (!adjustable) return
    const bar = divider.current!
    function measure() {
      const frame = workspace.current!
      const nav = navigation.current!
      const unit = parseFloat(getComputedStyle(nav).fontSize)
      setBounds({
        min: 8 * unit,
        max: Math.max(8 * unit, frame.clientWidth - bar.offsetWidth - 12 * unit),
        current: Math.round(nav.getBoundingClientRect().width),
      })
    }
    const observer = new ResizeObserver(measure)
    observer.observe(workspace.current!)
    observer.observe(navigation.current!)
    measure()
    return () => {
      observer.disconnect()
      drag.current = null
    }
  }, [adjustable])

  function resize(value: number) {
    setWidth(Math.max(bounds.min, Math.min(value, bounds.max)))
  }

  return (
    <div className="reader-workspace" ref={workspace}
      style={width === null ? undefined : { '--nav-width': width + 'px' } as CSSProperties}>
      <nav id="reader-navigation" className="reader-nav" aria-label="文書ナビゲーション" ref={navigation} hidden={!open}>{nav}</nav>
      {adjustable && <div className="reader-divider" ref={divider} role="separator" tabIndex={0}
        aria-label="ナビゲーションと本文の境界" aria-controls="reader-navigation reader-documents" aria-orientation="vertical"
        aria-valuemin={Math.round(bounds.min)} aria-valuemax={Math.round(bounds.max)} aria-valuenow={bounds.current}
        aria-valuetext={`ナビゲーション幅 ${bounds.current}px`}
        onPointerDown={event => {
          if (event.button !== 0 || !event.isPrimary) return
          event.preventDefault()
          event.currentTarget.focus()
          event.currentTarget.setPointerCapture(event.pointerId)
          drag.current = { pointer: event.pointerId, x: event.clientX, width: navigation.current!.getBoundingClientRect().width }
        }}
        onPointerMove={event => {
          const start = drag.current
          if (start?.pointer === event.pointerId) resize(start.width + event.clientX - start.x)
        }}
        onLostPointerCapture={() => { drag.current = null }}
        onDoubleClick={() => setWidth(null)}
        onKeyDown={event => {
          const step = event.shiftKey ? 32 : 8
          switch (event.key) {
            case 'ArrowLeft': resize(bounds.current - step); break
            case 'ArrowRight': resize(bounds.current + step); break
            case 'Home': resize(bounds.min); break
            case 'End': resize(bounds.max); break
            default: return
          }
          event.preventDefault()
        }} />}
      <main id="reader-documents" className="reader-documents" hidden={narrow && open}>{children}</main>
    </div>
  )
}
