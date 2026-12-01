import { useEffectEvent, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { parentPath, reorderRows, rowPlacement, tagBoundaryMove, treeMove, type ReorderRow } from './reorderRows.ts'
import type { Entry, Tree, TreeMove } from './types.ts'

type Drag = {
  row: ReorderRow
  handle: HTMLButtonElement
  pointerId: number
  x: number
  y: number
  started: boolean
  scrollFrame?: number
  marked?: HTMLElement
}

function moveDestination(target: Entry, input: TreeMove) {
  const position = { before: '前', after: '後', last: '子Pageの末尾' }[input.placement]
  return `「${target.title}」の${position}`
}

export function useTreeReorder(tree: Tree, showTags: boolean, current: string | null,
  onReorder: (input: TreeMove) => Promise<void>, expand: (path: string[]) => boolean) {
  const rows = useMemo(() => reorderRows(tree), [tree])
  const list = useRef<HTMLUListElement>(null)
  const drag = useRef<Drag | null>(null)
  const request = useRef<{ visible: boolean } | null>(null)
  const restoreFocus = useRef<{ key: string; revealParent: string | null } | null>(null)
  const [pending, setPending] = useState(false)
  const [status, setStatus] = useState('')

  function stopDrag() {
    const gesture = drag.current
    if (!gesture) return null
    drag.current = null
    if (gesture.scrollFrame !== undefined) cancelAnimationFrame(gesture.scrollFrame)
    if (gesture.marked) delete gesture.marked.dataset.reorderPlacement
    if (gesture.handle.hasPointerCapture(gesture.pointerId)) gesture.handle.releasePointerCapture(gesture.pointerId)
    return gesture
  }

  function cancel() {
    if (stopDrag()?.started) setStatus('並べ替えを取り消しました。')
  }

  const release = useEffectEvent((event: globalThis.PointerEvent) => {
    const gesture = drag.current
    if (gesture?.pointerId !== event.pointerId) return
    const moved = gesture.started || Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) >= 6
    const drop = moved ? dropAt(document.elementFromPoint(event.clientX, event.clientY), event.clientY, gesture) : null
    if (drop) {
      stopDrag()
      void submit(gesture.row, drop.input, drop.destination)
    } else cancel()
  })

  useLayoutEffect(() => {
    setStatus('')
    if (showTags) return
    function escape(event: globalThis.KeyboardEvent) {
      if (event.key === 'Escape' && drag.current) {
        event.preventDefault()
        cancel()
      }
    }
    function interrupted(event: globalThis.PointerEvent) {
      if (event.pointerId === drag.current?.pointerId) cancel()
    }
    const listeners = new AbortController()
    const capture = { signal: listeners.signal, capture: true }
    window.addEventListener('keydown', escape, capture)
    window.addEventListener('blur', cancel, { signal: listeners.signal })
    window.addEventListener('pointerup', release, capture)
    window.addEventListener('pointercancel', interrupted, capture)
    window.addEventListener('lostpointercapture', interrupted, capture)
    return () => {
      listeners.abort()
      stopDrag()
      if (request.current) request.current.visible = false
      restoreFocus.current = null
    }
  }, [tree.workshop.key, showTags, current])

  useLayoutEffect(() => {
    const restore = restoreFocus.current
    if (pending || !restore) return
    // 再取得後の祖先を展開し、次のDOM更新を待ってから移動したノブに戻す。
    const path = parentPath(rows, restore.revealParent)
    if (path && expand(path)) return
    restoreFocus.current = null
    const root = list.current
    if (!root || root.closest('[hidden]')) return
    const branch = root.querySelector<HTMLElement>(`li[data-entry-key="${CSS.escape(restore.key)}"]`)
    const handle = branch?.querySelector<HTMLButtonElement>(':scope > .reader-reorder')
    // 更新で行が差し替わった場合に復帰する。待機中に利用者が移したフォーカスは保つ。
    if (document.activeElement === document.body || document.activeElement === handle) {
      const target = handle ?? branch?.querySelector<HTMLButtonElement>(':scope > .reader-entry') ?? root
      target.focus({ preventScroll: true })
    }
  })

  async function submit(row: ReorderRow, input: TreeMove, destination: string) {
    if (request.current) return
    const attempt = { visible: true }
    request.current = attempt
    setPending(true)
    setStatus(`「${row.entry.title}」を移動しています…`)
    let revealParent: string | null = null
    try {
      await onReorder(input)
      if (attempt.visible) {
        revealParent = 'destination_parent_key' in input ? input.destination_parent_key : row.entry.parent
        setStatus(`「${row.entry.title}」を${destination}に移動しました。`)
      }
    } catch {
      if (attempt.visible) setStatus('')
    } finally {
      if (attempt.visible) restoreFocus.current = { key: row.entry.key, revealParent }
      request.current = null
      setPending(false)
    }
  }

  function dropAt(hit: Element | null, y: number, gesture: Drag) {
    const branch = hit?.closest<HTMLElement>('li.reader-branch')
    if (!branch || !list.current?.contains(branch)) return null
    const target = rows.get(branch.dataset.entryKey ?? '')
    if (!target) return null
    // 展開中の親の開閉ボタンは配下まで伸びる。挿入先の判定には見出し行の高さだけを使う。
    const rect = branch.querySelector(':scope > .reader-entry')!.getBoundingClientRect()
    const placement = rowPlacement(gesture.row.entry, target.entry, (y - rect.top) / rect.height)
    if (!placement) return null
    if (placement === 'tag-boundary') {
      const move = tagBoundaryMove(rows, gesture.row, target)
      if (!move) return null
      const firstTagRow = list.current.querySelector<HTMLElement>(`li[data-entry-key="${CSS.escape(move.firstTag.key)}"]`)
      const tagTop = firstTagRow?.getBoundingClientRect().top
      const pane = list.current.closest('.reader-nav-body')?.getBoundingClientRect()
      const boundary = tagTop !== undefined && pane && tagTop >= pane.top && tagTop < pane.bottom ? firstTagRow : null
      const kind = gesture.row.entry.kind
      return {
        input: move.input, branch: boundary ?? branch, marker: boundary ? 'before' : 'last',
        destination: kind === 'tag' ? 'Local Tagの先頭' : kind === 'page' ? 'Book直下のPageの末尾' : 'WorkShopのBookの末尾',
      }
    }
    const input = treeMove(rows, gesture.row, target.entry.key, placement)
    return input && { branch, input, marker: placement, destination: moveDestination(target.entry, input) }
  }

  function preview(gesture: Drag) {
    if (gesture.scrollFrame !== undefined) cancelAnimationFrame(gesture.scrollFrame)
    gesture.scrollFrame = undefined
    const hit = document.elementFromPoint(gesture.x, gesture.y)
    const drop = dropAt(hit, gesture.y, gesture)
    if (gesture.marked && gesture.marked !== drop?.branch) delete gesture.marked.dataset.reorderPlacement
    gesture.marked = drop?.branch
    if (drop) drop.branch.dataset.reorderPlacement = drop.marker

    // ナビの端に保持すると、指を止めたまま画面外の兄弟まで移動できる。
    const pane = list.current?.closest<HTMLElement>('.reader-nav-body')
    if (!pane || !pane.contains(hit) || pane.scrollHeight <= pane.clientHeight) return
    const rect = pane.getBoundingClientRect()
    const band = Math.min(48, rect.height / 4)
    const fromTop = gesture.y - rect.top
    const fromBottom = rect.bottom - gesture.y
    const nearest = Math.min(fromTop, fromBottom)
    if (nearest < 0 || nearest >= band) return
    const step = Math.ceil(12 * (1 - nearest / band)) * (fromTop < fromBottom ? -1 : 1)
    gesture.scrollFrame = requestAnimationFrame(() => {
      const previous = pane.scrollTop
      pane.scrollTop += step
      gesture.scrollFrame = undefined
      if (pane.scrollTop !== previous) preview(gesture)
    })
  }

  useLayoutEffect(() => {
    // 更新前に選んだ親・アンカー・版を、更新後に同じ座標にある行に読み替えない。
    cancel()
  }, [rows])

  function move(event: PointerEvent) {
    const gesture = drag.current
    if (gesture?.pointerId !== event.pointerId) return
    if (!gesture.started && Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) < 6) return
    gesture.started = true
    gesture.x = event.clientX
    gesture.y = event.clientY
    preview(gesture)
  }

  function handleProps(row: ReorderRow) {
    return {
      'aria-disabled': pending || undefined,
      onPointerDown(event: PointerEvent<HTMLButtonElement>) {
        if (request.current || drag.current || !event.isPrimary || event.button !== 0) return
        event.preventDefault()
        const handle = event.currentTarget
        handle.focus({ preventScroll: true })
        handle.setPointerCapture(event.pointerId)
        drag.current = { row, handle, pointerId: event.pointerId, x: event.clientX, y: event.clientY, started: false }
      },
      onBlur: cancel,
      onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
        if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey
          || (event.key !== 'ArrowUp' && event.key !== 'ArrowDown')) return
        event.preventDefault()
        if (request.current || drag.current || event.repeat) return
        const up = event.key === 'ArrowUp'
        const anchor = row.siblings[row.index + (up ? -1 : 1)]
        if (anchor) {
          const input = treeMove(rows, row, anchor.key, up ? 'before' : 'after')
          if (input) void submit(row, input, moveDestination(anchor, input))
        } else setStatus(`「${row.entry.title}」はすでに${up ? '先頭' : '末尾'}です。`)
      },
    }
  }

  return {
    rows, handleProps, status, cancel,
    listProps: { ref: list, onPointerMove: move },
  }
}
