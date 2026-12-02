import { useId, useMemo, useState, type ReactNode } from 'react'
import { countEntries, groupEntries, type EntryCount } from './tree.ts'
import { useTreeReorder } from './useTreeReorder.ts'
import type { Entry, Tree, TreeMove } from './types.ts'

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

export function Navigation({ tree, showTags, current, onOpen, onReorder }: {
  tree: Tree
  showTags: boolean
  current: string | null
  onOpen: (entry: Entry) => void
  onReorder: (input: TreeMove) => Promise<void>
}) {
  const { groups, counts } = useMemo(() => {
    const groups = groupEntries(tree.entries)
    return { groups, counts: countEntries(groups) }
  }, [tree.entries])
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set())
  const reorder = useTreeReorder(tree, showTags, current, onReorder, expand)
  const instructions = useId()

  function expand(path: string[]) {
    if (!path.some(key => collapsed.has(key))) return false
    setCollapsed(previous => {
      const next = new Set(previous)
      for (const key of path) next.delete(key)
      return next
    })
    return true
  }

  function toggle(key: string) {
    reorder.cancel()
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
      const row = reorder.rows.get(entry.key)
      return (
        <li key={entry.key} className="reader-branch" data-kind={entry.kind} data-entry-key={entry.key}>
          {children ? <button type="button" className="reader-disclosure" aria-expanded={expanded}
            aria-label={`${entry.title}を${expanded ? '折りたたむ' : '展開する'}`}
            onClick={() => toggle(entry.key)}>{expanded ? '▾' : '▸'}</button>
            : <span className="reader-branch-mark" aria-hidden="true" />}
          <EntryButton entry={entry} count={counts.get(entry.key)} current={current} onOpen={onOpen} />
          <button type="button" className="reader-reorder" aria-label={`${entry.title}の並べ替え`}
            disabled={!row} aria-describedby={row ? instructions : undefined}
            aria-keyshortcuts={row ? 'Alt+ArrowUp Alt+ArrowDown' : undefined}
            title={row ? 'ドラッグまたは Alt + ↑ / ↓ で並べ替え' : undefined} {...(row && reorder.handleProps(row))}>
            <svg width="12" height="16" viewBox="0 0 12 16" fill="currentColor" aria-hidden="true">
              <circle cx="3" cy="3" r="1.5" /><circle cx="9" cy="3" r="1.5" />
              <circle cx="3" cy="8" r="1.5" /><circle cx="9" cy="8" r="1.5" />
              <circle cx="3" cy="13" r="1.5" /><circle cx="9" cy="13" r="1.5" />
            </svg>
          </button>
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
          <li key={entry.key} className="reader-branch" data-kind="tag" data-entry-key={entry.key}>
            <span className="reader-branch-mark" aria-hidden="true" />
            <EntryButton entry={entry} current={current} onOpen={onOpen} />
            {entry.scope && <span className="reader-tag-scope">{scopeLabels[entry.scope]}</span>}
          </li>
        ))}
      </ul>
    )
  }

  const roots = groups.get(null)
  return <>
    <div className="reader-reorder-message" role="status">{reorder.status}</div>
    {roots?.length ? <>
      <span id={instructions} hidden>
        Pageを別のPageの上端・下端に置くとその前・後へ、中央に置くと子Pageの末尾へ移動します。
        BookやBook Local Tagに置くと、そのBook直下のPageの末尾に移動します。
        BookをWorkShop Local Tagに置くと、Bookの末尾に移動します。
        Local Tagを所属先のBookやPageに置くと、Local Tagの先頭に移動します。
        Altキーと上下の矢印キーで兄弟の順番を変更できます。
      </span>
      <ul className="reader-tree" aria-label={`${tree.workshop.title}の文書ツリー`} tabIndex={-1} {...reorder.listProps}>
        {renderBranch(roots)}
      </ul>
    </> : <p className="reader-status">文書はありません。</p>}
  </>
}
