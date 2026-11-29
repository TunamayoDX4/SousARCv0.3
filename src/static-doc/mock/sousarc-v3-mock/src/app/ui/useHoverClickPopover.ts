import { useEffect, useRef, useState } from 'react'
import type { PointerEvent } from 'react'

export type PopoverMode = 'closed' | 'hover' | 'pinned'

/** The boundary contains both the trigger and its popup, including the hover bridge. */
export function useHoverClickPopover() {
  const boundaryRef = useRef<HTMLElement>(null)
  const [mode, setMode] = useState<PopoverMode>('closed')

  useEffect(() => {
    if (mode === 'closed') return

    function outsideClick(event: MouseEvent) {
      if (event.target instanceof Node && !boundaryRef.current?.contains(event.target)) {
        setMode('closed')
      }
    }

    document.addEventListener('click', outsideClick, true)
    return () => document.removeEventListener('click', outsideClick, true)
  }, [mode])

  function onPointerEnter(event: PointerEvent<HTMLElement>) {
    if (event.pointerType === 'touch') return
    setMode((previous) => previous === 'pinned' ? previous : 'hover')
  }

  function onPointerLeave(event: PointerEvent<HTMLElement>) {
    if (event.relatedTarget instanceof Node && boundaryRef.current?.contains(event.relatedTarget)) return
    setMode((previous) => previous === 'hover' ? 'closed' : previous)
  }

  return {
    boundaryRef,
    mode,
    isOpen: mode !== 'closed',
    boundaryProps: { onPointerEnter, onPointerLeave },
    pin: () => setMode('pinned'),
  }
}
