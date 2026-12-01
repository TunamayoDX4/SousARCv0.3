import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { ReaderHttpError } from './api.ts'
import { reorderRows, type ReorderRow } from './reorderRows.ts'
import type { Entry, ReorderEntries, Tree } from './types.ts'

type Placement = ReorderEntries['placement']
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

const emptyNotice = { status: '', alert: '' }

export function useTreeReorder(tree: Tree, showTags: boolean, current: string | null,
  onReorder: (input: ReorderEntries) => Promise<void>) {
  const rows = useMemo(() => reorderRows(tree), [tree])
  const list = useRef<HTMLUListElement>(null)
  const drag = useRef<Drag | null>(null)
  const request = useRef<{ visible: boolean } | null>(null)
  const focusKey = useRef<string | null>(null)
  const [pending, setPending] = useState(false)
  const [notice, setNotice] = useState(emptyNotice)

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
    if (stopDrag()?.started) setNotice({ status: '並べ替えを取り消しました。', alert: '' })
  }

  useLayoutEffect(() => {
    setNotice(emptyNotice)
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
    window.addEventListener('pointercancel', interrupted, capture)
    window.addEventListener('lostpointercapture', interrupted, capture)
    return () => {
      listeners.abort()
      stopDrag()
      if (request.current) request.current.visible = false
      focusKey.current = null
    }
  }, [tree.workshop.key, showTags, current])

  useLayoutEffect(() => {
    const key = focusKey.current
    if (pending || key === null) return
    focusKey.current = null
    const root = list.current
    if (!root || root.closest('[hidden]')) return
    const branch = root.querySelector<HTMLElement>(`li[data-entry-key="${CSS.escape(key)}"]`)
    const handle = branch?.querySelector<HTMLButtonElement>(':scope > .reader-reorder')
    // 更新で行が差し替わった場合に復帰する。待機中に利用者が移したフォーカスは保つ。
    if (document.activeElement === document.body || document.activeElement === handle) {
      const target = handle ?? branch?.querySelector<HTMLButtonElement>(':scope > .reader-entry') ?? root
      target.focus({ preventScroll: true })
    }
  }, [pending, tree])

  async function submit(row: ReorderRow, anchor: Entry, placement: Placement) {
    if (request.current) return
    const attempt = { visible: true }
    request.current = attempt
    setPending(true)
    setNotice({ status: `「${row.entry.title}」を移動しています…`, alert: '' })
    try {
      await onReorder({ source_key: row.entry.key, anchor_key: anchor.key, placement, base_revision: row.revision })
      if (attempt.visible) setNotice({
        status: `「${row.entry.title}」を「${anchor.title}」の${placement === 'before' ? '前' : '後'}に移動しました。`,
        alert: '',
      })
    } catch (error) {
      if (attempt.visible) setNotice({ status: '', alert: error instanceof ReaderHttpError && error.status === 409
        ? '並び順が更新されています。最新の順番を確認して、もう一度並べ替えてください。'
        : '並べ替えに失敗しました。文書ツリーを確認して、もう一度お試しください。' })
    } finally {
      if (attempt.visible) focusKey.current = row.entry.key
      request.current = null
      setPending(false)
    }
  }

  function dropAt(hit: Element | null, y: number, gesture: Drag) {
    const branch = hit?.closest<HTMLElement>('li.reader-branch')
    if (!branch || !list.current?.contains(branch)) return null
    const anchor = rows.get(branch.dataset.entryKey ?? '')
    const source = rows.get(gesture.row.entry.key)
    if (!source || !anchor || source.siblings !== anchor.siblings || source === anchor
      || source.entry.parent !== gesture.row.entry.parent || source.entry.kind !== gesture.row.entry.kind) return null
    // 展開中の親の開閉ボタンは配下まで伸びる。挿入先の判定には見出し行の高さだけを使う。
    const rect = branch.querySelector(':scope > .reader-entry')!.getBoundingClientRect()
    if (y < rect.top || y >= rect.bottom) return null
    const placement: Placement = y < rect.top + rect.height / 2 ? 'before' : 'after'
    if (anchor.index === source.index + (placement === 'before' ? 1 : -1)) return null
    return { branch, anchor: anchor.entry, placement }
  }

  function preview(gesture: Drag) {
    if (gesture.scrollFrame !== undefined) cancelAnimationFrame(gesture.scrollFrame)
    gesture.scrollFrame = undefined
    const hit = document.elementFromPoint(gesture.x, gesture.y)
    const drop = dropAt(hit, gesture.y, gesture)
    if (gesture.marked && gesture.marked !== drop?.branch) delete gesture.marked.dataset.reorderPlacement
    gesture.marked = drop?.branch
    if (drop) drop.branch.dataset.reorderPlacement = drop.placement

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
    if (drag.current?.started) preview(drag.current)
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

  function up(event: PointerEvent) {
    const gesture = drag.current
    if (gesture?.pointerId !== event.pointerId) return
    const drop = gesture.started ? dropAt(document.elementFromPoint(event.clientX, event.clientY), event.clientY, gesture) : null
    if (drop) {
      stopDrag()
      void submit(gesture.row, drop.anchor, drop.placement)
    } else cancel()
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
        if (anchor) void submit(row, anchor, up ? 'before' : 'after')
        else setNotice({ status: `「${row.entry.title}」はすでに${up ? '先頭' : '末尾'}です。`, alert: '' })
      },
    }
  }

  return {
    rows, handleProps, notice, cancel,
    listProps: { ref: list, onPointerMove: move, onPointerUp: up },
  }
}
