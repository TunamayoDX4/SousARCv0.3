import type { CollectionItem, CollectionSort } from './collectionTypes.ts'
import type { ReorderEntries } from './types.ts'

const names = new Intl.Collator('ja', { numeric: true })

export function sortCollection(items: readonly CollectionItem[], sort: CollectionSort): readonly CollectionItem[] {
  if (sort === 'manual') return items
  const direction = sort === 'name-asc' ? 1 : -1
  // 同名の項目は昇順・降順ともに元の本棚順を保つ。
  return items.toSorted((a, b) => direction * names.compare(a.entry.title, b.entry.title))
}

interface CollectionOrderRow {
  group: string
  siblings: readonly string[]
  index: number
}

export function collectionOrder(items: readonly CollectionItem[]) {
  const groups = new Map<string, string[]>()
  for (const { entry } of items) {
    const group = JSON.stringify([entry.workshop, entry.parent, entry.kind, entry.scope])
    const keys = groups.get(group)
    if (keys) keys.push(entry.key)
    else groups.set(group, [entry.key])
  }
  const rows = new Map<string, CollectionOrderRow>()
  for (const [group, siblings] of groups) {
    if (siblings.length < 2) continue
    siblings.forEach((key, index) => rows.set(key, { group, siblings, index }))
  }
  return rows
}

type Rows = ReadonlyMap<string, CollectionOrderRow>
type Placement = ReorderEntries['placement']

export function collectionMove(rows: Rows, source: string, anchor: string, placement: Placement,
  revision: string): ReorderEntries | null {
  const from = rows.get(source)
  const to = rows.get(anchor)
  if (!from || !to || from.group !== to.group || source === anchor) return null
  if (to.index === from.index + (placement === 'before' ? 1 : -1)) return null
  return { source_key: source, anchor_key: anchor, placement, base_revision: revision }
}

export function keyboardCollectionMove(rows: Rows, source: string, up: boolean, revision: string) {
  const row = rows.get(source)
  const anchor = row?.siblings[row.index + (up ? -1 : 1)]
  return anchor === undefined ? null : collectionMove(rows, source, anchor, up ? 'before' : 'after', revision)
}

export function collectionDropPosition(rect: Pick<DOMRectReadOnly, 'left' | 'top' | 'width' | 'height'>,
  x: number, y: number, horizontal: boolean, rtl: boolean): Placement {
  const before = horizontal ? x < rect.left + rect.width / 2 : y < rect.top + rect.height / 2
  return (horizontal && rtl ? !before : before) ? 'before' : 'after'
}
