import { useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent } from 'react'
import type { Entry, Tree } from './types.ts'

type Modifiers = Pick<MouseEvent, 'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey'>
type Press = { button: HTMLButtonElement; x: number; y: number; time: number }
type TouchPress = Press & { pointerId: number }

const tapInterval = 350
const tapDistance = 12

function unmodified(event: Modifiers) {
  return !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey
}

function nearby(press: Press, event: { clientX: number; clientY: number }) {
  return Math.hypot(press.x - event.clientX, press.y - event.clientY) <= tapDistance
}

export function useEntryActivation(tree: Tree, showTags: boolean, open: boolean, tab: number, current: string | null,
  onSelect: (key: string, modifiers: Modifiers) => void, onOpen: (entry: Entry) => void) {
  const touch = useRef<TouchPress | null>(null)
  const priorTap = useRef<Press | null>(null)
  const mouse = useRef<{ button: HTMLButtonElement; double: boolean } | null>(null)
  const touchClick = useRef<HTMLButtonElement | null>(null)

  function reset() {
    touch.current = null
    priorTap.current = null
    mouse.current = null
  }

  useLayoutEffect(() => {
    if (!open) return
    const listeners = new AbortController()
    const capture = { signal: listeners.signal, capture: true }
    window.addEventListener('pointerdown', event => {
      const button = event.target instanceof Element ? event.target.closest('button.reader-entry') : null
      if (event.pointerType !== 'touch') touchClick.current = null
      if (event.pointerType === 'touch' || button !== mouse.current?.button || event.button !== 0) mouse.current = null
      if (event.pointerType !== 'touch' || !event.isPrimary || button !== priorTap.current?.button) priorTap.current = null
      touch.current = null
    }, capture)
    window.addEventListener('pointermove', event => {
      if (touch.current?.pointerId === event.pointerId && !nearby(touch.current, event)) reset()
    }, capture)
    window.addEventListener('pointerup', event => {
      // 行の外で終わった場合は、次のタップと組にしない。
      if (touch.current?.pointerId === event.pointerId) reset()
    }, { signal: listeners.signal })
    for (const type of ['scroll', 'wheel', 'pointercancel', 'dragstart', 'contextmenu', 'keydown']) {
      window.addEventListener(type, reset, capture)
    }
    window.addEventListener('blur', reset, { signal: listeners.signal })
    return () => {
      listeners.abort()
      reset()
    }
  }, [tree, showTags, open, tab, current])

  function fromTouch(event: MouseEvent<HTMLButtonElement>) {
    const native = event.nativeEvent as globalThis.MouseEvent & {
      pointerType?: string
      sourceCapabilities?: { firesTouchEvents: boolean }
    }
    return native.pointerType === 'touch' || native.sourceCapabilities?.firesTouchEvents
      || (event.detail > 0 && touchClick.current === event.currentTarget)
  }

  function entryProps(entry: Entry) {
    return {
      onPointerDown(event: PointerEvent<HTMLButtonElement>) {
        if (event.pointerType !== 'touch' || !event.isPrimary || event.button !== 0) return
        const button = event.currentTarget
        touchClick.current = button
        touch.current = { button, pointerId: event.pointerId, x: event.clientX, y: event.clientY, time: event.timeStamp }
      },
      onPointerUp(event: PointerEvent<HTMLButtonElement>) {
        const press = touch.current
        if (!press || event.pointerId !== press.pointerId) return
        touch.current = null
        const button = event.currentTarget
        if (press.button !== button || event.timeStamp - press.time > tapInterval || !nearby(press, event)
          || document.elementFromPoint(event.clientX, event.clientY)?.closest('button.reader-entry') !== button) {
          reset()
          return
        }
        const last = priorTap.current
        const plain = unmodified(event)
        if (plain && last?.button === button && event.timeStamp - last.time <= tapInterval && nearby(last, event)) {
          reset()
          onOpen(entry)
        } else {
          priorTap.current = plain ? { button, x: event.clientX, y: event.clientY, time: event.timeStamp } : null
          onSelect(entry.key, event)
        }
      },
      onClick(event: MouseEvent<HTMLButtonElement>) {
        if (fromTouch(event)) {
          event.preventDefault()
          return
        }
        if (event.button !== 0) return
        const button = event.currentTarget
        const previous = mouse.current
        mouse.current = unmodified(event) && event.detail > 0
          ? { button, double: event.detail === 2 && previous?.button === button } : null
        if (!mouse.current?.double) onSelect(entry.key, event)
      },
      onDoubleClick(event: MouseEvent<HTMLButtonElement>) {
        if (!fromTouch(event) && event.button === 0 && unmodified(event)
          && mouse.current?.button === event.currentTarget && mouse.current.double) {
          reset()
          onOpen(entry)
        }
      },
      onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
        if (event.altKey || (event.key !== 'Enter' && event.key !== ' ')) return
        event.preventDefault()
        if (event.repeat) return
        if (event.key === 'Enter') onOpen(entry)
        else onSelect(entry.key, event)
      },
    }
  }

  return { entryProps, reset }
}
