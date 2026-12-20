import { useId, useLayoutEffect, useMemo, useState, type ComponentProps, type KeyboardEvent, type ReactNode } from 'react'
import { countEntries, groupEntries, type EntryCount } from './tree.ts'
import { emptySelection, retainSelection, selectedBranches, selectRow, singleSelectedRow, treeOrder } from './treeSelection.ts'
import { useEntryActivation } from './useEntryActivation.ts'
import { useTreeReorder } from './useTreeReorder.ts'
import type { Entry, Tree, TreeMove } from './types.ts'

const scopeLabels = { global: 'Global', workshop: 'WorkShop Local', book: 'Book Local' } as const

function EntryMenu({ entry }: { entry: Entry }) {
  return <button type="button" data-reader-menu aria-label={entry.title + 'のメニュー'} aria-haspopup="menu">⋯</button>
}

function EntryButton({ entry, count, current, pressed, selectionHelp, activation }: {
  entry: Entry
  count?: EntryCount
  current: string | null
  pressed: boolean
  selectionHelp: string
  activation: ComponentProps<'button'>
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
    <button type="button" className="reader-entry" {...activation}
      onClick={event => {
        activation.onClick?.(event)
        if (event.button === 0 && !event.defaultPrevented) event.currentTarget.focus({ preventScroll: true })
      }}
      aria-describedby={count ? `${countId} ${selectionHelp}` : selectionHelp}
      aria-pressed={pressed} aria-current={current === entry.key ? 'page' : undefined}
      aria-keyshortcuts="Enter Space Shift+Space Control+Space Meta+Space Control+C Meta+C">
      <span className="reader-entry-banner">
        <strong>{entry.title}</strong>
        {count && <span className="reader-entry-count" aria-hidden="true" title={countDescription}>{countLabel}</span>}
      </span>
      {entry.id && <small>{entry.id}</small>}
      {count && <span id={countId} hidden>{countDescription}</span>}
    </button>
  )
}

export function Navigation({ tree, showTags, current, tab, open, onCopyLink, onOpen, onReorder }: {
  tree: Tree
  showTags: boolean
  current: string | null
  tab: number
  open: boolean
  onCopyLink: (entry: Entry) => void
  onOpen: (entry: Entry) => void
  onReorder: (input: TreeMove) => Promise<void>
}) {
  const { groups, counts, order, tags } = useMemo(() => {
    const groups = groupEntries(tree.entries)
    return { groups, counts: countEntries(groups), order: treeOrder(groups), tags: tree.entries.filter(entry => entry.kind === 'tag') }
  }, [tree.entries])
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set())
  const [selection, setSelection] = useState({ tree: emptySelection, tags: emptySelection })
  const branches = useMemo(() => selectedBranches(order, selection.tree), [order, selection.tree])
  const visible = useMemo(() => (showTags ? tags : treeOrder(groups, collapsed)).map(entry => entry.key),
    [showTags, tags, groups, collapsed])
  const view = showTags ? 'tags' : 'tree'
  const activation = useEntryActivation(tree, showTags, open, tab, current, (key, modifiers) => {
    setSelection(previous => ({ ...previous, [view]: selectRow(previous[view], visible, key, modifiers) }))
  }, onOpen)
  const reorder = useTreeReorder(tree, showTags, current, tab, open, branches, onReorder, expand)
  const instructions = useId()
  const selectionHelp = useId()

  useLayoutEffect(() => {
    const documentKeys = new Set(tree.entries.map(entry => entry.key))
    const tagKeys = new Set(tags.map(entry => entry.key))
    setSelection(previous => {
      const kept = { tree: retainSelection(previous.tree, documentKeys), tags: retainSelection(previous.tags, tagKeys) }
      return kept.tree === previous.tree && kept.tags === previous.tags ? previous : kept
    })
  }, [tree.entries, tags])

  const selectionInstructions = <span id={selectionHelp} hidden>
    クリック、タップ、またはSpaceで選択します。Ctrl（MacではCommand）を押しながら選択を切り替え、
    Shiftを押しながら表示中の行を範囲選択できます。1行だけ選択してCtrl+C（MacではCommand+C）でリンクをコピーします。
    同じ行をダブルクリックするか、ダブルタップするか、Enterを押すと開きます。
  </span>

  function copySelected(event: KeyboardEvent<HTMLUListElement>) {
    if (!open || event.defaultPrevented || event.nativeEvent.isComposing || event.altKey || event.shiftKey
      || !(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 'c') return
    const row = event.target
    if (!(row instanceof HTMLButtonElement) || !row.matches('.reader-entry') || row.ownerDocument.activeElement !== row
      || row.ownerDocument.getSelection()?.isCollapsed === false) return
    const key = singleSelectedRow(selection[view], visible)
    if (key === null) return
    const entry = tree.entries.find(entry => entry.key === key)
    if (!entry) return
    event.preventDefault()
    if (!event.repeat) onCopyLink(entry)
  }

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
    activation.reset()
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
          <EntryButton entry={entry} count={counts.get(entry.key)} current={current}
            pressed={branches.effective.has(entry.key)} selectionHelp={selectionHelp}
            activation={activation.entryProps(entry)} />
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
          <EntryMenu entry={entry} />
          {expanded && children && <ul>{renderBranch(children)}</ul>}
        </li>
      )
    })
  }

  if (showTags) {
    if (!tags.length) return <p className="reader-status">タグはありません。</p>
    return <>
      {selectionInstructions}
      <ul className="reader-tree" aria-label="タグ一覧" onKeyDown={copySelected}>
        {tags.map(entry => (
          <li key={entry.key} className="reader-branch" data-kind="tag" data-entry-key={entry.key}>
            <span className="reader-branch-mark" aria-hidden="true" />
            <EntryButton entry={entry} current={current}
              pressed={selection.tags.explicit.has(entry.key)} selectionHelp={selectionHelp}
              activation={activation.entryProps(entry)} />
            <EntryMenu entry={entry} />
            {entry.scope && <span className="reader-tag-scope">{scopeLabels[entry.scope]}</span>}
          </li>
        ))}
      </ul>
    </>
  }

  const roots = groups.get(null)
  return <>
    <div className="reader-reorder-message" role="status">{reorder.status}</div>
    {roots?.length ? <>
      {selectionInstructions}
      <span id={instructions} hidden>
        Pageを別のPageの上端・下端に置くとその前・後へ、中央に置くと子Pageの末尾へ移動します。
        BookやBook Local Tagに置くと、そのBook直下のPageの末尾に移動します。
        BookをWorkShop Local Tagに置くと、Bookの末尾に移動します。
        Local Tagを所属先のBookやPageに置くと、Local Tagの先頭に移動します。
        Altキーと上下の矢印キーで兄弟の順番を変更できます。
      </span>
      <ul className="reader-tree" aria-label={`${tree.workshop.title}の文書ツリー`}
        tabIndex={-1} {...reorder.listProps} onKeyDown={copySelected}>
        {renderBranch(roots)}
      </ul>
    </> : <p className="reader-status">文書はありません。</p>}
  </>
}
