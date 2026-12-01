import { useId, useMemo, useState, type ReactNode } from 'react'
import { countEntries, groupEntries, type EntryCount } from './tree.ts'
import type { Entry, Tree } from './types.ts'

const scopeLabels = { global: 'Global', workshop: 'WorkShop Local', book: 'Book Local' } as const

function EntryButton({ entry, count, current, onOpen }: {
  entry: Entry
  count?: EntryCount
  current: string | null
  onOpen: (entry: Entry) => void
}) {
  const countId = useId()
  let countLabel = ''
  let countDescription = ''
  if (count) {
    const kind = entry.kind === 'book' ? 'Book' : 'Page'
    countLabel = `${count.directPages}/${count.documents}`
    countDescription = `直下のPageは${count.directPages}件、${kind}自身と配下のPageを合わせて${count.documents}件`
    if (count.documentsWithTags !== undefined) {
      countLabel += `(${count.documentsWithTags})`
      countDescription += `、Book Local Tagも含めて${count.documentsWithTags}件`
    }
  }

  return (
    <button type="button" className="reader-entry"
      aria-describedby={count ? countId : undefined}
      aria-current={current === entry.key ? 'page' : undefined} onClick={() => onOpen(entry)}>
      <span className="reader-entry-banner">
        <strong>{entry.title}</strong>
        {count && <span className="reader-entry-count" aria-hidden="true" title={countDescription}>{countLabel}</span>}
      </span>
      {entry.id && <small>{entry.id}</small>}
      {count && <span id={countId} hidden>{countDescription}</span>}
    </button>
  )
}

export function Navigation({ tree, showTags, current, onOpen }: {
  tree: Tree
  showTags: boolean
  current: string | null
  onOpen: (entry: Entry) => void
}) {
  const { groups, counts } = useMemo(() => {
    const groups = groupEntries(tree.entries)
    return { groups, counts: countEntries(groups) }
  }, [tree.entries])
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
        <li key={entry.key} className="reader-branch" data-kind={entry.kind}>
          {children ? <button type="button" className="reader-disclosure" aria-expanded={expanded}
            aria-label={`${entry.title}を${expanded ? '折りたたむ' : '展開する'}`}
            onClick={() => toggle(entry.key)}>{expanded ? '▾' : '▸'}</button>
            : <span className="reader-branch-mark" aria-hidden="true" />}
          <EntryButton entry={entry} count={counts.get(entry.key)} current={current} onOpen={onOpen} />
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
          <li key={entry.key} className="reader-branch" data-kind="tag">
            <span className="reader-branch-mark" aria-hidden="true" />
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
