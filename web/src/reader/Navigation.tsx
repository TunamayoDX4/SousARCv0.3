import { useMemo, useState, type ReactNode } from 'react'
import { groupEntries } from './tree.ts'
import type { Entry, Tree } from './types.ts'

const scopeLabels = { global: 'Global', workshop: 'WorkShop Local', book: 'Book Local' } as const

function EntryButton({ entry, current, onOpen }: {
  entry: Entry
  current: string | null
  onOpen: (entry: Entry) => void
}) {
  return (
    <button type="button" className={`reader-entry reader-entry--${entry.kind}`}
      aria-current={current === entry.key ? 'page' : undefined} onClick={() => onOpen(entry)}>
      <strong>{entry.title}</strong>
      {entry.id && <small>{entry.id}</small>}
    </button>
  )
}

export function Navigation({ tree, showTags, current, onOpen }: {
  tree: Tree
  showTags: boolean
  current: string | null
  onOpen: (entry: Entry) => void
}) {
  const groups = useMemo(() => groupEntries(tree.entries), [tree.entries])
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set())

  function toggle(key: string) {
    setCollapsed(previous => {
      const next = new Set(previous)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  }

  function renderBranch(entries: Entry[]): ReactNode {
    return entries.map(entry => {
      const children = groups.get(entry.key)
      const expanded = !collapsed.has(entry.key)
      return (
        <li key={entry.key}>
          <div className="reader-tree-row">
            {children && (
              <button type="button" className="reader-disclosure" aria-expanded={expanded}
                aria-label={`${entry.title}を${expanded ? '折りたたむ' : '展開する'}`}
                onClick={() => toggle(entry.key)}>{expanded ? '▾' : '▸'}</button>
            )}
            <EntryButton entry={entry} current={current} onOpen={onOpen} />
          </div>
          {expanded && children && <ul>{renderBranch(children)}</ul>}
        </li>
      )
    })
  }

  if (showTags) {
    const tags = tree.entries.filter(entry => entry.kind === 'tag')
    if (!tags.length) return <p className="reader-status">タグはありません。</p>
    return (
      <ul className="reader-tree" aria-label="タグ一覧">
        {tags.map(entry => (
          <li key={entry.key}>
            <EntryButton entry={entry} current={current} onOpen={onOpen} />
            {entry.scope && <span className="reader-tag-scope">{scopeLabels[entry.scope]}</span>}
          </li>
        ))}
      </ul>
    )
  }

  const roots = groups.get(null)
  return roots?.length ? (
    <ul className="reader-tree" aria-label={`${tree.workshop.title}の文書ツリー`}>
      {renderBranch(roots)}
    </ul>
  ) : <p className="reader-status">文書はありません。</p>
}
