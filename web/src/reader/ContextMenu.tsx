import { Fragment, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { KeyboardEvent, MouseEvent, PointerEvent, ReactNode } from 'react'
import { createPortal } from 'react-dom'
import type { ContextMenuProps, MenuAnchor, MenuItem, MenuSnapshot } from './contextMenuTypes'
import { composeMenu, menuSnapshot } from './menuStack'
import './context-menu.css'

export function contextMenuAnchor(event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>): MenuAnchor | null {
  const keyboard = 'key' in event
  if (keyboard && (event.ctrlKey || event.altKey || event.metaKey ||
    !(event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey)))) return null
  event.preventDefault()
  event.stopPropagation()
  const control = event.target instanceof Element ? event.target.closest<HTMLElement>('button, a[href], [tabindex]') : null
  const trigger = control && event.currentTarget.contains(control) ? control : event.currentTarget
  if (keyboard) {
    const rect = trigger.getBoundingClientRect()
    return { trigger, x: rect.left, y: rect.bottom }
  }
  return { trigger, x: event.clientX, y: event.clientY }
}

type Row = {
  item: Exclude<MenuItem, { kind: 'separator' }>
  key: string
  separated: boolean
  children: Row[]
}

// A label can occur more than once. Preserve each row across insertions elsewhere in the list.
function menuRows(items: MenuItem[]): Row[] {
  const rows: Row[] = []
  const occurrences = new Map<string, number>()
  let separated = false
  for (const item of items) {
    if (item.kind === 'separator') {
      separated = rows.length > 0
      continue
    }
    const children = item.kind === 'submenu' ? menuRows(item.items) : []
    let key = 'id:' + item.id
    if (item.id === undefined) {
      const name = item.kind + ':' + item.label
      const occurrence = occurrences.get(name) ?? 0
      occurrences.set(name, occurrence + 1)
      key = 'label:' + occurrence + ':' + name
    }
    rows.push({ item, children, separated, key })
    separated = false
  }
  return rows
}

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max))
type Panel = HTMLUListElement
const displayedMenus = new WeakMap<Panel, MenuItem[]>()

export function currentContextMenu(): MenuSnapshot | null {
  const menus = document.querySelectorAll<Panel>('body > .reader-context-menu')
  const panel = menus[menus.length - 1]
  return panel ? menuSnapshot(displayedMenus.get(panel) ?? []) : null
}

function panelsIn(root: Panel) {
  return [root, ...root.querySelectorAll<Panel>('[role="menu"]')]
}

function ownerOf(panel: Panel) {
  return panel.previousElementSibling as HTMLButtonElement
}

function enabledItems(panel: Panel) {
  return Array.from(panel.querySelectorAll<HTMLButtonElement>(':scope > li > button:enabled'))
}

// A fixed descendant uses viewport coordinates even when the ancestor list scrolls.
// Place parents before children so every owner rectangle reflects its final position.
function positionPanels(panels: Panel[], anchor: MenuAnchor) {
  const viewport = window.visualViewport
  const left = (viewport?.offsetLeft ?? 0) + 8
  const top = (viewport?.offsetTop ?? 0) + 8
  const width = Math.max(1, (viewport?.width ?? window.innerWidth) - 16)
  const height = Math.max(1, (viewport?.height ?? window.innerHeight) - 16)
  panels[0].style.setProperty('--menu-width', width + 'px')
  panels[0].style.setProperty('--menu-height', height + 'px')
  for (const [depth, panel] of panels.entries()) {
    const rect = panel.getBoundingClientRect()
    let x: number, y: number
    if (depth) {
      const parent = panels[depth - 1].getBoundingClientRect()
      const row = ownerOf(panel).getBoundingClientRect()
      if (row.bottom <= parent.top || row.top >= parent.bottom) return depth
      const rightSpace = left + width - parent.right
      const leftSpace = parent.left - left
      const right = rightSpace >= rect.width || rightSpace >= leftSpace
      panel.dataset.side = right ? 'right' : 'left'
      x = right ? parent.right : parent.left - rect.width
      y = row.top
    } else if ('placement' in anchor) {
      const trigger = anchor.trigger.getBoundingClientRect()
      x = trigger.right - rect.width
      y = trigger.bottom
    } else {
      x = anchor.x
      y = anchor.y
    }
    panel.style.left = clamp(x, left, left + width - rect.width) + 'px'
    panel.style.top = clamp(y, top, top + height - rect.height) + 'px'
  }
  return panels.length
}

function focusIn(panel: Panel, target: HTMLElement = enabledItems(panel)[0] ?? panel) {
  target.focus({ preventScroll: true })
  if (target === panel) return
  const row = target.getBoundingClientRect()
  const top = panel.getBoundingClientRect().top + panel.clientTop
  if (row.top < top) panel.scrollTop += row.top - top
  else if (row.bottom > top + panel.clientHeight) panel.scrollTop += row.bottom - top - panel.clientHeight
}

type Point = { x: number; y: number }

// Intersect the pointer trajectory with the child's near edge, allowing a small aiming margin.
function towardChild(from: Point | null, to: Point, child: Panel) {
  if (!from || from.x === to.x) return false
  const rect = child.getBoundingClientRect()
  const edge = child.dataset.side === 'left' ? rect.right : rect.left
  const distance = (edge - from.x) / (to.x - from.x)
  const y = from.y + (to.y - from.y) * distance
  return distance >= 1 && y >= rect.top - 8 && y <= rect.bottom + 8
}

export function ContextMenu({ anchor, items, label = 'コンテキストメニュー', onClose }: ContextMenuProps) {
  const id = useId()
  const root = useRef<Panel>(null)
  const [invoker] = useState(() => document.activeElement instanceof HTMLElement ? document.activeElement : null)
  const [open, setOpen] = useState<string[]>([])
  const pendingFocus = useRef<number | null>(0)
  const focusHistory = useRef<HTMLElement[]>([])
  const closing = useRef(false)
  const hoverTimer = useRef<number | undefined>(undefined)
  const hovered = useRef<HTMLButtonElement | null>(null)
  const pointer = useRef<Point | null>(null)
  const rows = useMemo(() => menuRows(composeMenu([{ op: 'add', items }])), [items])

  function cancelHover() {
    hovered.current = null
    window.clearTimeout(hoverTimer.current)
  }

  function dismiss(restoreFocus: boolean) {
    if (closing.current) return
    closing.current = true
    cancelHover()
    if (restoreFocus) {
      if (anchor.trigger.isConnected) anchor.trigger.focus({ preventScroll: true })
      if (document.activeElement !== anchor.trigger && invoker?.isConnected) invoker.focus({ preventScroll: true })
    }
    onClose()
  }

  function rememberFocus(element: HTMLElement) {
    const history = [element]
    let panel = element.closest<Panel>('[role="menu"]')
    while (panel) {
      history.push(panel)
      if (panel === root.current) break
      const owner = ownerOf(panel)
      history.push(owner)
      panel = owner.closest<Panel>('[role="menu"]')
    }
    focusHistory.current = history
  }

  useLayoutEffect(() => {
    const menu = root.current
    if (!menu) {
      dismiss(true)
      return
    }
    if (import.meta.env.DEV) displayedMenus.set(menu, items)
    const panels = panelsIn(menu)
    function position() {
      const visible = positionPanels(panels, anchor)
      if (panels[visible]?.contains(document.activeElement)) {
        // The owner scrolled out of view. Keep the new scroll position when its child closes.
        const parent = panels[visible - 1]
        const bounds = parent.getBoundingClientRect()
        const firstVisible = enabledItems(parent).find(button => {
          const rect = button.getBoundingClientRect()
          return rect.top >= bounds.top && rect.bottom <= bounds.bottom
        })
        const target = firstVisible ?? parent
        target.focus({ preventScroll: true })
      }
      if (open.length >= visible) setOpen(open.slice(0, visible - 1))
    }
    position()
    const active = document.activeElement
    if (pendingFocus.current !== null) {
      focusIn(panels[pendingFocus.current] ?? menu)
      pendingFocus.current = null
    } else if (!menu.contains(active) || active?.matches(':disabled, [role="menu"]')) {
      const target = focusHistory.current.find(el => menu.contains(el) && !el.matches(':disabled'))
      const panel = target?.closest<Panel>('[role="menu"]') ?? menu
      focusIn(panel, target === panel ? undefined : target)
    }

    const outside = (event: Event) => {
      if (!(event.target instanceof Node) || menu.contains(event.target)) return
      // A menu button handles its own toggle on click, after pointerdown and focusin.
      if ('placement' in anchor && anchor.trigger.contains(event.target)) return
      dismiss(false)
    }
    const observer = new ResizeObserver(position)
    panels.forEach(panel => observer.observe(panel))
    if ('placement' in anchor) observer.observe(anchor.trigger)
    const listeners = new AbortController()
    const options = { signal: listeners.signal, capture: true }
    document.addEventListener('pointerdown', outside, options)
    document.addEventListener('click', outside, options)
    document.addEventListener('focusin', outside, options)
    document.addEventListener('scroll', position, options)
    window.addEventListener('resize', position, options)
    window.visualViewport?.addEventListener('resize', position, options)
    window.visualViewport?.addEventListener('scroll', position, options)
    return () => {
      observer.disconnect()
      listeners.abort()
    }
  })
  useLayoutEffect(() => cancelHover, [])

  function keyDown(event: KeyboardEvent<Panel>) {
    if (event.nativeEvent.isComposing) return
    const target = event.target as HTMLElement
    const panel = target.closest<Panel>('[role="menu"]')!
    const panels = panelsIn(root.current!)
    const buttons = enabledItems(panel)
    const index = buttons.indexOf(target as HTMLButtonElement)
    const button = buttons[index]
    cancelHover()
    switch (event.key) {
      case 'Escape':
      case 'ArrowLeft':
        if (panels.length > 1) {
          const owner = ownerOf(panels.at(-1)!)
          setOpen(open.slice(0, panels.length - 2))
          focusIn(panels.at(-2)!, owner)
        } else if (event.key === 'Escape') dismiss(true)
        break
      case 'Tab':
        // Continue native tab traversal from the invoking control.
        event.stopPropagation()
        dismiss(true)
        return
      case 'ArrowDown':
      case 'ArrowUp':
      case 'Home':
      case 'End': {
        if (!buttons.length) break
        const next = {
          Home: 0, End: buttons.length - 1,
          ArrowDown: (index + 1) % buttons.length,
          ArrowUp: (index <= 0 ? buttons.length : index) - 1,
        }[event.key]
        const depth = panels.indexOf(panel)
        if (open.length > depth) setOpen(open.slice(0, depth))
        focusIn(panel, buttons[next])
        break
      }
      case 'ArrowRight':
        if (button?.hasAttribute('aria-haspopup')) button.click()
        break
      case 'Enter':
      case ' ':
        button?.click()
        break
      default: return
    }
    event.preventDefault()
    event.stopPropagation()
  }

  function hover(event: PointerEvent<HTMLButtonElement>, row: Row, branch: string[]) {
    // Scrolling the panel can fire pointerenter on a sibling under a
    // stationary cursor. Only actual pointer movement should switch branches.
    const button = event.currentTarget
    if (event.pointerType === 'touch' || row.item.disabled || hovered.current === button) return
    cancelHover()
    hovered.current = button
    const child = button.closest<Panel>('[role="menu"]')!.querySelector<Panel>(':scope > li > [role="menu"]')
    if (child ? ownerOf(child) === button : !row.children.length) return
    const aiming = child && towardChild(pointer.current, { x: event.clientX, y: event.clientY }, child)
    hoverTimer.current = window.setTimeout(() => {
      if (button.isConnected && !button.disabled) setOpen(row.children.length ? [...branch, row.key] : branch)
    }, aiming ? 375 : 120)
  }

  function panelView(entries: Row[], branch: string[], label: string): ReactNode {
    const depth = branch.length
    return <ul ref={depth === 0 ? root : undefined} className="reader-context-menu" id={id + '-' + depth}
      role="menu" aria-label={label} tabIndex={-1}
      onKeyDown={depth === 0 ? keyDown : undefined}
      onFocus={depth === 0 ? event => rememberFocus(event.target) : undefined}
      onPointerMove={depth === 0 ? event => { pointer.current = { x: event.clientX, y: event.clientY } } : undefined}
      onContextMenu={depth === 0 ? event => { event.preventDefault(); event.stopPropagation() } : undefined}>
      {entries.map(row => {
        const { item } = row
        const group = item.kind === 'submenu'
        const expanded = group && !item.disabled && open[depth] === row.key
        return <Fragment key={row.key}>
          {row.separated && <li role="none"><hr /></li>}
          <li role="none">
            <button type="button" role="menuitem" tabIndex={-1} disabled={item.disabled}
              data-danger={item.kind === 'action' && item.danger || undefined}
              aria-haspopup={group ? 'menu' : undefined} aria-expanded={group ? expanded : undefined}
              aria-controls={expanded ? id + '-' + (depth + 1) : undefined}
              onPointerMove={event => hover(event, row, branch)} onPointerLeave={cancelHover}
              onClick={event => {
                event.stopPropagation()
                if (closing.current) return
                cancelHover()
                if (item.kind === 'submenu') {
                  pendingFocus.current = depth + 1
                  setOpen([...branch, row.key])
                } else {
                  dismiss(true)
                  item.run()
                }
              }}>
              {item.label}{group && <span className="reader-menu-arrow" aria-hidden="true" />}
            </button>
            {expanded && panelView(row.children, [...branch, row.key], item.label)}
          </li>
        </Fragment>
      })}
    </ul>
  }

  return rows.length ? createPortal(panelView(rows, [], label), document.body) : null
}
