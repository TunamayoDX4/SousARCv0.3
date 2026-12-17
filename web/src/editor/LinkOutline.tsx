import { useId, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent } from 'react'
import { ResourceStatus } from '../reader/ResourceStatus.tsx'
import { readerRoutes } from '../reader/api.ts'
import { useResource } from '../reader/useResource.ts'
import { linkOutlineHeadings, linkOutlineRows } from './linkOutlineTree.ts'
import type { LinkOutlineProps } from './linkPicker.ts'
import './linkOutline.css'

export function LinkOutline({ entry, pending, onBack, onSelect }: LinkOutlineProps) {
  const { result, retry } = useResource('document', readerRoutes.document(entry.key))
  const body = result.phase === 'ready' ? result.value : null
  const headings = useMemo(() => linkOutlineHeadings(body), [body])
  const [query, setQuery] = useState('')
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set())
  const [searchCollapsed, setSearchCollapsed] = useState<ReadonlySet<string>>(() => new Set())
  const [active, setActive] = useState<string>()
  const input = useRef<HTMLInputElement>(null)
  const whole = useRef<HTMLButtonElement>(null)
  const composing = useRef(false)
  const id = useId()
  const searching = !!query.trim()
  const rows = useMemo(() => linkOutlineRows(headings, query, searching ? searchCollapsed : collapsed),
    [headings, query, searching, searchCollapsed, collapsed])
  const match = rows.findIndex(row => row.matched)
  const tabStop = rows.some(row => row.anchor === active) ? active : rows[match]?.anchor ?? rows[0]?.anchor

  function select(anchor: string | null) {
    if (!pending) onSelect(anchor)
  }

  function toggle(anchor: string) {
    if (pending) return
    const update = searching ? setSearchCollapsed : setCollapsed
    update(previous => {
      const next = new Set(previous)
      if (!next.delete(anchor)) next.add(anchor)
      return next
    })
  }

  function rowId(anchor: string) {
    return `${id}-${anchor}`
  }

  function focusRow(index: number) {
    if (index === -1) whole.current?.focus()
    else if (rows[index]) document.getElementById(rowId(rows[index].anchor))?.focus()
  }

  function handleKey(event: KeyboardEvent, from: 'search' | number) {
    if (pending || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const row = typeof from === 'number' ? rows[from] : undefined
    switch (event.key) {
      case 'Enter':
        event.preventDefault()
        if (event.repeat) return
        if (from !== 'search' || !searching) select(row?.anchor ?? null)
        else if (match !== -1) select(rows[match].anchor)
        break
      case 'ArrowDown':
        event.preventDefault()
        focusRow(from === 'search' ? match : from + 1)
        break
      case 'ArrowUp':
        event.preventDefault()
        if (from === -1) input.current?.focus()
        else focusRow(from === 'search' ? rows.length - 1 : from - 1)
        break
      case 'ArrowLeft':
        if (!row) return
        event.preventDefault()
        if (row.expanded) toggle(row.anchor)
        else if (row.parent) focusRow(rows.findIndex(item => item.anchor === row.parent))
        break
      case 'ArrowRight':
        if (row?.expanded === undefined || from === 'search') return
        event.preventDefault()
        if (row.expanded) focusRow(from + 1)
        else toggle(row.anchor)
        break
    }
  }

  return <div className="link-outline" aria-busy={pending || undefined}
    onCompositionStart={() => { composing.current = true }}
    onCompositionEnd={() => { composing.current = false }}
    onKeyDownCapture={event => {
      if (!composing.current && !event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229) return
      if (event.key !== 'Enter' && !event.key.startsWith('Arrow')) return
      event.stopPropagation()
      if (event.key === 'Enter' && event.target !== input.current) event.preventDefault()
    }}>
    <div className="link-outline__header">
      <button type="button" disabled={pending} onClick={onBack}>リンク先の検索に戻る</button>
      <strong>{entry.title}</strong>
    </div>
    <input ref={input} type="search" autoFocus aria-label="文書内を検索" placeholder="文書内を検索"
      value={query} disabled={pending} onChange={event => {
        setQuery(event.target.value)
        setSearchCollapsed(new Set())
      }} onKeyDown={event => handleKey(event, 'search')} />
    <div className="link-outline__destinations">
      <button ref={whole} type="button" className="link-outline__row" disabled={pending}
        onClick={() => select(null)} onKeyDown={event => handleKey(event, -1)}>文書全体</button>
      <div inert={pending || undefined}>
        <ResourceStatus phase={result.phase} name="文書の見出し" retry={retry} />
        {result.phase === 'ready' && rows.length === 0 && <p className="reader-status" role="status">
          {searching && body ? '一致する見出しがありません。' : '見出しがありません。'}
        </p>}
      </div>
      {rows.length > 0 && <div role="tree" aria-label="文書の見出し">
        {rows.map((row, index) => {
          const title = row.title || '（無題）'
          return <button key={row.anchor} id={rowId(row.anchor)} type="button" role="treeitem"
            className="link-outline__row link-outline__heading" aria-label={`${title} (H${row.level})`}
            aria-level={row.depth} aria-posinset={row.position} aria-setsize={row.size} aria-expanded={row.expanded}
            style={{ '--outline-depth': row.depth - 1 } as CSSProperties} tabIndex={row.anchor === tabStop ? 0 : -1}
            disabled={pending} onFocus={() => setActive(row.anchor)} onClick={() => select(row.anchor)}
            onKeyDown={event => handleKey(event, index)}>
            <span className="link-outline__toggle" aria-hidden="true" onClick={row.expanded === undefined ? undefined : event => {
              event.stopPropagation()
              toggle(row.anchor)
            }}>{row.expanded === undefined ? '' : row.expanded ? '▾' : '▸'}</span>
            <span className="link-outline__level" aria-hidden="true">H{row.level}</span>
            <span>{title}</span>
          </button>
        })}
      </div>}
    </div>
  </div>
}
