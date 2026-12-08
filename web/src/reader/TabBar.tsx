import { useLayoutEffect, useRef, type KeyboardEvent } from 'react'

import type { DropTarget } from './layout.ts'

export interface TabItem { id: number; label: string }

export function TabBar({ tabs, active, paneId, panelId, select, move, add, close }: {
  paneId: number; panelId: string; move: (id: number, target: DropTarget) => void
  tabs: TabItem[]; active: number; select: (id: number) => void; add: () => void; close: (id: number) => void
}) {
  const list = useRef<HTMLDivElement>(null)
  const focusTab = useRef(false)
  useLayoutEffect(() => {
    const button = list.current?.querySelector<HTMLButtonElement>('[aria-selected="true"]')
    if (focusTab.current) {
      button?.focus({ preventScroll: true })
      focusTab.current = false
    }
    button?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }, [active, tabs.length])

  function keyDown(event: KeyboardEvent, index: number) {
    const last = tabs.length - 1
    if (event.altKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      event.preventDefault()
      const left = event.key === 'ArrowLeft'
      const neighbor = tabs[index + (left ? -1 : 1)]
      if (neighbor) {
        const id = tabs[index].id
        move(id, { kind: 'group', pane: paneId, [left ? 'before' : 'after']: neighbor.id })
        requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(`#reader-tab-${id}`)?.focus({ preventScroll: true }))
      }
      return
    }
    let next: number
    switch (event.key) {
      case 'Delete':
        event.preventDefault()
        focusTab.current = true
        close(tabs[index].id)
        return
      case 'ArrowLeft': next = index === 0 ? last : index - 1; break
      case 'ArrowRight': next = index === last ? 0 : index + 1; break
      case 'Home': next = 0; break
      case 'End': next = last; break
      default: return
    }
    event.preventDefault()
    focusTab.current = true
    select(tabs[next].id)
  }

  return (
    <div className="reader-tab-bar">
      <div className="reader-tabs" ref={list} role="tablist" aria-label="閲覧タブ">
        {tabs.map(({ id, label }, index) => (
          <div className="reader-tab-item" key={id} role="presentation" data-tab-id={id} data-active={active === id}>
            <button id={`reader-tab-${id}`} type="button" role="tab" aria-selected={active === id}
              aria-controls={panelId} tabIndex={active === id ? 0 : -1} title={label}
              onClick={() => select(id)} onKeyDown={event => keyDown(event, index)}>{label}</button>
            <button type="button" className="reader-tab-close" aria-label={`${label}を閉じる`}
              tabIndex={active === id ? 0 : -1} onClick={() => {
                focusTab.current = true
                close(id)
              }}>×</button>
          </div>
        ))}
      </div>
      <button type="button" className="reader-tab-add" aria-label="新しいタブを開く" title="新しいタブを開く"
        onClick={() => { focusTab.current = true; add() }}>＋</button>
    </div>
  )
}
