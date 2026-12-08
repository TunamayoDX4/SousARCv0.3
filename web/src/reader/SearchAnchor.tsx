import { useMemo, useState } from 'react'
import { readerRoutes } from './api.ts'
import { ResourceStatus } from './ResourceStatus'
import { groupEntries } from './tree.ts'
import type { Tree, Workshop } from './types.ts'
import type { SearchDraft } from './searchSettings.ts'
import { useResource } from './useResource'

function pagesIn(tree?: Tree, book?: string) {
  if (!tree) return []
  if (!book) return tree.entries.filter(row => row.kind === 'page')
  const children = groupEntries(tree.entries)
  const pending = [...(children.get(book) ?? [])]
  const pages = []
  for (const entry of pending) {
    if (entry.kind !== 'page') continue
    pages.push(entry)
    for (const child of children.get(entry.key) ?? []) pending.push(child)
  }
  return pages
}

export function SearchAnchor({ anchor, workshops, tree, book, across, change }: {
  anchor: SearchDraft['anchor']; workshops: Workshop[]; tree?: Tree; book?: string; across: boolean
  change: (anchor: SearchDraft['anchor']) => void
}) {
  const [selected, setSelected] = useState(anchor?.workshop ?? tree?.workshop.key ?? workshops[0]?.key)
  const workshop = across ? selected : tree?.workshop.key
  const other = useResource('tree', workshop && workshop !== tree?.workshop.key ? readerRoutes.tree(workshop) : null)
  const source = workshop === tree?.workshop.key ? tree : other.result.phase === 'ready' ? other.result.value : undefined
  const pages = useMemo(() => pagesIn(source, book), [source, book])
  return <fieldset className="search-anchor"><legend>距離の起点</legend>
    {across && <label>起点のWorkShop<select value={workshop ?? ''} onChange={event => {
      setSelected(event.target.value)
      change(undefined)
    }}>{workshops.map(item => <option key={item.key} value={item.key}>{item.title}</option>)}</select></label>}
    <label>アンカーページ<select value={anchor?.page ?? ''} disabled={!source} onChange={event => {
      change(event.target.value && workshop ? { workshop, page: event.target.value } : undefined)
    }}>
      <option value="">指定しない</option>
      {pages.map(page => <option key={page.key} value={page.key}>{page.title}{page.id && ' · ' + page.id}</option>)}
    </select></label>
    <ResourceStatus name="起点のページ一覧" phase={other.result.phase} retry={other.retry} />
  </fieldset>
}
