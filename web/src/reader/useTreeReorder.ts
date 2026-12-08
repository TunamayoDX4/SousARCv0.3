import { useEffectEvent, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { dropTreeMove, keyboardTreeMove, moveRoots, parentPath, reorderRows, type ReorderRow } from './reorderRows.ts'
import type { Tree, TreeMove } from './types.ts'

type Drag = {
  row: ReorderRow
  roots: ReorderRow[]
  rows: ReturnType<typeof reorderRows>
  handle: HTMLButtonElement
  pointerId: number
  x: number
  y: number
  started: boolean
  scrollFrame?: number
  marked?: HTMLElement
}

export function useTreeReorder(tree: Tree, showTags: boolean, current: string | null, tab: number, open: boolean,
  selection: { effective: ReadonlySet<string>; roots: readonly string[] },
  onReorder: (input: TreeMove) => Promise<void>, expand: (path: string[]) => boolean) {
  const rows = useMemo(() => reorderRows(tree), [tree])
  const list = useRef<HTMLUListElement>(null)
  const drag = useRef<Drag | null>(null)
  const request = useRef<{ visible: boolean } | null>(null)
  const restoreFocus = useRef<{ key: string; reveal: boolean; focus: boolean } | null>(null)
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
      void submit(gesture.row, gesture.handle, drop.input, drop.destination)
    } else cancel()
  })

  useLayoutEffect(() => {
    setStatus('')
    if (showTags || !open) return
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
  }, [tree.workshop.key, showTags, current, tab, open])

  useLayoutEffect(() => {
    const restore = restoreFocus.current
    if (pending || !restore) return
    // 再取得後の祖先を展開し、次のDOM更新を待ってから移動したノブに戻す。
    const path = restore.reveal ? parentPath(rows, rows.get(restore.key)?.entry.parent ?? null) : null
    if (path && expand(path)) return
    restoreFocus.current = null
    const root = list.current
    if (!restore.focus || !root || root.closest('[hidden]')) return
    const branch = root.querySelector<HTMLElement>(`li[data-entry-key="${CSS.escape(restore.key)}"]`)
    const handle = branch?.querySelector<HTMLButtonElement>(':scope > .reader-reorder')
    // 更新で行が差し替わった場合に復帰する。待機中に利用者が移したフォーカスは保つ。
    if (document.activeElement === document.body || document.activeElement === handle) {
      const target = handle ?? branch?.querySelector<HTMLButtonElement>(':scope > .reader-entry') ?? root
      target.focus({ preventScroll: true })
    }
  })

  async function submit(row: ReorderRow, handle: HTMLButtonElement, input: TreeMove, destination: string) {
    if (request.current) return
    const attempt = { visible: true }
    request.current = attempt
    setPending(true)
    const source = 'entries' in input ? `${input.entries.length}件`
      : `「${rows.get(input.source_key)?.entry.title ?? row.entry.title}」`
    setStatus(`${source}を移動しています…`)
    let reveal = false
    let focus = true
    function focusMoved(event: FocusEvent) {
      if (event.target !== handle) focus = false
    }
    document.addEventListener('focusin', focusMoved)
    try {
      await onReorder(input)
      if (attempt.visible) {
        reveal = true
        setStatus(`${source}を${destination}に移動しました。`)
      }
    } catch {
      if (attempt.visible) setStatus('')
    } finally {
      document.removeEventListener('focusin', focusMoved)
      if (attempt.visible) restoreFocus.current = { key: row.entry.key, reveal, focus }
      request.current = null
      setPending(false)
    }
  }

  function dropAt(hit: Element | null, y: number, gesture: Drag) {
    const branch = hit?.closest<HTMLElement>('li.reader-branch')
    if (!branch || !list.current?.contains(branch)) return null
    const target = gesture.rows.get(branch.dataset.entryKey ?? '')
    if (!target) return null
    // 展開中の親の開閉ボタンは配下まで伸びる。挿入先の判定には見出し行の高さだけを使う。
    const rect = branch.querySelector(':scope > .reader-entry')!.getBoundingClientRect()
    const move = dropTreeMove(gesture.rows, gesture.roots, target, (y - rect.top) / rect.height)
    if (!move) return null
    if (move.firstTag) {
      const firstTagRow = list.current.querySelector<HTMLElement>(`li[data-entry-key="${CSS.escape(move.firstTag.key)}"]`)
      const tagTop = firstTagRow?.getBoundingClientRect().top
      const pane = list.current.closest('.reader-nav-body')?.getBoundingClientRect()
      const boundary = tagTop !== undefined && pane && tagTop >= pane.top && tagTop < pane.bottom ? firstTagRow : null
      if (boundary) return { ...move, branch: boundary, marker: 'before' }
    }
    return { ...move, branch }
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
  }, [rows, selection])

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
    function pick() {
      return moveRoots(rows, selection, row.entry.key)
    }

    return {
      'aria-disabled': pending || undefined,
      onPointerDown(event: PointerEvent<HTMLButtonElement>) {
        if (request.current || drag.current || !event.isPrimary || event.button !== 0) return
        event.preventDefault()
        const handle = event.currentTarget
        handle.focus({ preventScroll: true })
        const roots = pick()
        if (!roots) {
          setStatus('選択した項目はまとめて移動できません。')
          return
        }
        handle.setPointerCapture(event.pointerId)
        drag.current = { row, roots, rows, handle, pointerId: event.pointerId, x: event.clientX, y: event.clientY, started: false }
      },
      onBlur: cancel,
      onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
        if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey
          || (event.key !== 'ArrowUp' && event.key !== 'ArrowDown')) return
        event.preventDefault()
        if (request.current || drag.current || event.repeat) return
        const roots = pick()
        const move = roots && keyboardTreeMove(rows, roots, event.key === 'ArrowUp')
        if (move) void submit(row, event.currentTarget, move.input, move.destination)
        else setStatus('この方向には移動できません。')
      },
    }
  }

  return {
    rows, handleProps, status, cancel,
    listProps: { ref: list, onPointerMove: move },
  }
}
