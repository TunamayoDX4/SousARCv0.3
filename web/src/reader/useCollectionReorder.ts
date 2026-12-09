import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { ReaderHttpError } from './api.ts'
import { collectionDropPosition, collectionMove, collectionOrder, keyboardCollectionMove } from './collectionOrder.ts'
import type { CollectionItem, CollectionLayout, DocumentCollectionProps } from './collectionTypes.ts'
import type { ReorderEntries } from './types.ts'

type Gesture = {
  key: string
  pointerId: number
  handle: HTMLButtonElement
  x: number
  y: number
  marked?: HTMLElement
}

const rowSelector = '[data-collection-key]'
const handleSelector = '.document-collection-reorder'

export function useCollectionReorder(items: CollectionItem[], layout: CollectionLayout, revision: string | null,
  onReorder: DocumentCollectionProps['onReorder']) {
  const rows = useMemo(() => collectionOrder(revision === null ? [] : items), [items, revision])
  const root = useRef<HTMLDivElement>(null)
  const gesture = useRef<Gesture | null>(null)
  const request = useRef(false)
  const outdated = useRef(new Map<string, string>())
  const restore = useRef<string | null>(null)
  const [pending, setPending] = useState(false)
  const [message, setMessage] = useState<{ text: string; error?: boolean } | null>(null)

  function cancel() {
    const active = gesture.current
    if (!active) return
    gesture.current = null
    if (active.marked) delete active.marked.dataset.collectionPlacement
    if (active.handle.hasPointerCapture(active.pointerId)) active.handle.releasePointerCapture(active.pointerId)
  }

  useLayoutEffect(() => {
    const window = root.current?.ownerDocument.defaultView
    window?.addEventListener('blur', cancel)
    return () => {
      window?.removeEventListener('blur', cancel)
      // 更新前のドラッグを、新しい一覧やレイアウトの座標に読み替えない。
      cancel()
    }
  }, [layout, revision, rows])

  useLayoutEffect(() => {
    const element = root.current
    const key = restore.current
    if (pending || !element || !key) return
    restore.current = null
    const doc = element.ownerDocument
    if (doc.activeElement !== doc.body) return
    const row = element.querySelector(`[data-collection-key="${CSS.escape(key)}"]`)
    const target = row?.querySelector<HTMLElement>(handleSelector)
      ?? row?.querySelector<HTMLElement>('[data-collection-open]')
    target?.focus({ preventScroll: true })
  })

  function canSubmit(key: string) {
    const row = rows.get(key)
    return row && !request.current && outdated.current.get(row.group) !== revision
  }

  async function submit(input: ReorderEntries, handle: HTMLButtonElement) {
    const row = rows.get(input.source_key)
    if (!onReorder || !row || !canSubmit(input.source_key)) return
    const doc = handle.ownerDocument
    let retainFocus = doc.activeElement === handle
    function focusMoved(event: FocusEvent) {
      if (event.target !== handle) retainFocus = false
    }
    request.current = true
    setPending(true)
    setMessage({ text: '並べ替えを保存しています…' })
    doc.addEventListener('focusin', focusMoved)
    try {
      await onReorder(input)
      // 保存後の再取得が完了するまで、同じ版で続けて送信しない。
      outdated.current.set(row.group, input.base_revision)
      setMessage({ text: '並べ替えを保存しました。' })
    } catch (error) {
      if (error instanceof ReaderHttpError && error.status === 409) {
        outdated.current.set(row.group, input.base_revision)
        setMessage({ text: '文書の順序が更新されたため、並べ替えを保存できませんでした。', error: true })
      } else {
        setMessage({ text: '並べ替えを保存できませんでした。', error: true })
      }
    } finally {
      doc.removeEventListener('focusin', focusMoved)
      restore.current = retainFocus ? input.source_key : null
      request.current = false
      setPending(false)
    }
  }

  function dropAt(event: PointerEvent<HTMLDivElement>, active: Gesture) {
    if (revision === null || Math.hypot(event.clientX - active.x, event.clientY - active.y) < 6) return null
    const element = root.current
    const hit = element?.ownerDocument.elementFromPoint(event.clientX, event.clientY)
    const row = hit?.closest<HTMLElement>(rowSelector)
    if (!row || !element?.contains(row)) return null
    const rect = row.getBoundingClientRect()
    const horizontal = layout === 'small' && [row.previousElementSibling, row.nextElementSibling].some(
      sibling => sibling && Math.abs(sibling.getBoundingClientRect().top - rect.top) < 1,
    )
    const rtl = horizontal && getComputedStyle(row).direction === 'rtl'
    const placement = collectionDropPosition(rect, event.clientX, event.clientY, horizontal, rtl)
    const input = collectionMove(rows, active.key, row.dataset.collectionKey ?? '', placement, revision)
    return input && { row, input, marker: horizontal ? `inline-${placement}` : placement }
  }

  function handleProps(key: string) {
    const row = rows.get(key)
    if (!row) return null
    return {
      'aria-disabled': pending || outdated.current.get(row.group) === revision || undefined,
      onPointerDown(event: PointerEvent<HTMLButtonElement>) {
        if (!event.isPrimary || event.button !== 0 || gesture.current || !canSubmit(key)) return
        event.preventDefault()
        const handle = event.currentTarget
        handle.focus({ preventScroll: true })
        handle.setPointerCapture(event.pointerId)
        gesture.current = { key, handle, pointerId: event.pointerId, x: event.clientX, y: event.clientY }
      },
      onBlur: cancel,
      onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
        if (event.key === 'Escape' && gesture.current) {
          event.preventDefault()
          cancel()
          return
        }
        if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey
          || (event.key !== 'ArrowUp' && event.key !== 'ArrowDown')) return
        event.preventDefault()
        if (revision === null || event.repeat || gesture.current || !canSubmit(key)) return
        const input = keyboardCollectionMove(rows, key, event.key === 'ArrowUp', revision)
        if (input) void submit(input, event.currentTarget)
        else setMessage({ text: 'この方向には移動できません。' })
      },
    }
  }

  function cancelPointer(event: PointerEvent<HTMLDivElement>) {
    if (gesture.current?.pointerId === event.pointerId) cancel()
  }

  return {
    hasHandles: rows.size > 0, handleProps, message,
    surfaceProps: {
      ref: root,
      onPointerMove(event: PointerEvent<HTMLDivElement>) {
        const active = gesture.current
        if (active?.pointerId !== event.pointerId) return
        const drop = dropAt(event, active)
        if (active.marked && active.marked !== drop?.row) delete active.marked.dataset.collectionPlacement
        active.marked = drop?.row
        if (drop) drop.row.dataset.collectionPlacement = drop.marker
      },
      onPointerUp(event: PointerEvent<HTMLDivElement>) {
        const active = gesture.current
        if (active?.pointerId !== event.pointerId) return
        const drop = dropAt(event, active)
        cancel()
        if (drop) void submit(drop.input, active.handle)
      },
      onPointerCancel: cancelPointer,
      onLostPointerCapture: cancelPointer,
    },
  }
}
