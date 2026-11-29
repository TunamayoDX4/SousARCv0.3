import { useId, useLayoutEffect, useRef, useState } from 'react'
import type { CSSProperties } from 'react'
import { useHoverClickPopover } from '../ui/useHoverClickPopover.ts'
import { mockNotifications } from './mockNotifications.ts'
import type { NotificationItem } from './mockNotifications.ts'
import '../../style/Notifications.css'

interface PopoverLayout {
  left: number
  maxHeight: number
  arrowX: number
}

export default function NotificationWidget({ items = mockNotifications }: { items?: readonly NotificationItem[] }) {
  const { boundaryRef, boundaryProps, mode, isOpen, pin } = useHoverClickPopover()
  const popoverRef = useRef<HTMLDivElement>(null)
  const panelRef = useRef<HTMLElement>(null)
  const listRef = useRef<HTMLUListElement>(null)
  const [layout, setLayout] = useState<PopoverLayout | null>(null)
  const [openedIds, setOpenedIds] = useState<ReadonlySet<string>>(() => new Set())
  const id = useId()
  const panelId = `${id}-notifications`
  const headingId = `${id}-heading`
  const noteId = `${id}-new-tab-note`
  const unreadCount = items.filter((item) => !openedIds.has(item.id)).length

  useLayoutEffect(() => {
    const boundary = boundaryRef.current
    const popover = popoverRef.current
    const panel = panelRef.current
    const list = listRef.current
    if (!isOpen || !boundary || !popover || !panel || !list) return
    const header = boundary.closest('header')
    let frame = 0

    const update = () => {
      frame = 0
      const anchor = boundary.getBoundingClientRect()
      const width = popover.getBoundingClientRect().width
      const viewportWidth = document.documentElement.clientWidth
      const left = Math.max(8, Math.min(anchor.right - width, viewportWidth - width - 8))
      const rows = Array.from(list.children).slice(0, 6)
      const rowsHeight = rows.reduce((height, row) => height + row.getBoundingClientRect().height, 0)
      const panelStyle = getComputedStyle(panel)
      const borderHeight = parseFloat(panelStyle.borderTopWidth) + parseFloat(panelStyle.borderBottomWidth)
      const contentHeight = rows.length ? rowsHeight : panel.scrollHeight
      const availableHeight = window.innerHeight - (header?.getBoundingClientRect().height ?? anchor.bottom)
      const next = {
        left: left - anchor.left,
        maxHeight: Math.max(0, Math.min(contentHeight + borderHeight, availableHeight * 0.8)),
        arrowX: Math.max(12, Math.min(anchor.left + anchor.width / 2 - left, width - 12)),
      }
      setLayout((previous) => previous?.left === next.left && previous.maxHeight === next.maxHeight
        && previous.arrowX === next.arrowX ? previous : next)
    }

    function scheduleUpdate() {
      if (!frame) frame = requestAnimationFrame(update)
    }

    update()
    const resize = new ResizeObserver(scheduleUpdate)
    resize.observe(boundary)
    resize.observe(panel)
    resize.observe(list)
    for (const row of Array.from(list.children).slice(0, 6)) resize.observe(row)
    if (header) resize.observe(header)
    window.addEventListener('resize', scheduleUpdate)
    return () => {
      cancelAnimationFrame(frame)
      resize.disconnect()
      window.removeEventListener('resize', scheduleUpdate)
    }
  }, [boundaryRef, isOpen, items])

  function markOpened(id: string) {
    setOpenedIds((previous) => previous.has(id) ? previous : new Set([...previous, id]))
  }

  return (
    <section id="notify-balloon" ref={boundaryRef} {...boundaryProps}>
      <button type="button" className="balloon notification-trigger" onClick={pin}
        aria-label={`通知、未読${unreadCount}件`} aria-expanded={isOpen} aria-controls={panelId}>
        <span aria-hidden="true">ℹ️</span>
        {unreadCount > 0 && <span className="notify-count" aria-hidden="true">{unreadCount > 99 ? '99+' : unreadCount}</span>}
      </button>
      <span className="notification-sr-only" role="status" aria-atomic="true">未読の通知は{unreadCount}件です。</span>
      {isOpen && <div ref={popoverRef} className="notification-popover" data-mode={mode} style={layout ? {
        left: layout.left,
        '--notification-max-height': `${layout.maxHeight}px`,
        '--notification-arrow-x': `${layout.arrowX}px`,
      } as CSSProperties : undefined}>
        <section id={panelId} ref={panelRef} className="notification-panel" aria-labelledby={headingId}>
          <h2 id={headingId} className="notification-sr-only">通知一覧</h2>
          <p id={noteId} hidden>別タブで開きます。元の画面の仮編集を保持して資料を読めます。</p>
          <ul ref={listRef} className="notification-list">
            {items.map((item) => <li key={item.id}>
              <a href={item.href} target="_blank" rel="noopener noreferrer" aria-describedby={noteId}
                data-opened={openedIds.has(item.id)} onClick={() => markOpened(item.id)}
                onAuxClick={(event) => { if (event.button === 1) markOpened(item.id) }}>
                <span className="notification-copy">
                  <strong>{item.title} <small>（別タブ）</small></strong>
                  <span>{item.description}</span>
                </span>
                <span className="notification-state">{openedIds.has(item.id) ? '既読' : '未読'}</span>
              </a>
            </li>)}
          </ul>
          {items.length === 0 && <p className="notification-empty">通知はありません。</p>}
        </section>
      </div>}
    </section>
  )
}
