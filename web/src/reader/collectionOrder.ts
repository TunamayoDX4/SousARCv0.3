import type { CollectionItem, CollectionResponse, CollectionSort } from './collectionTypes.ts'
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
  revision: string
}

export function collectionOrder(collection: CollectionResponse | null) {
  const rows = new Map<string, CollectionOrderRow>()
  if (!collection) return rows
  const groups = new Map<string, { siblings: string[]; revision: string }>()
  for (const { entry } of collection.items) {
    const revision = entry.kind === 'page' ? collection.order_revision
      : entry.kind === 'tag' && entry.scope === 'book' ? collection.tag_order_revision : undefined
    if (revision == null) continue
    const group = JSON.stringify([entry.workshop, entry.parent, entry.kind])
    const current = groups.get(group)
    if (current) current.siblings.push(entry.key)
    else groups.set(group, { siblings: [entry.key], revision })
  }
  for (const [group, { siblings, revision }] of groups) {
    if (siblings.length < 2) continue
    siblings.forEach((key, index) => rows.set(key, { group, siblings, index, revision }))
  }
  return rows
}

type Rows = ReadonlyMap<string, CollectionOrderRow>
type Placement = ReorderEntries['placement']

export function collectionMove(rows: Rows, source: string, anchor: string, placement: Placement): ReorderEntries | null {
  const from = rows.get(source)
  const to = rows.get(anchor)
  if (!from || !to || from.group !== to.group || source === anchor) return null
  if (to.index === from.index + (placement === 'before' ? 1 : -1)) return null
  return { source_key: source, anchor_key: anchor, placement, base_revision: from.revision }
}

export function keyboardCollectionMove(rows: Rows, source: string, up: boolean) {
  const row = rows.get(source)
  const anchor = row?.siblings[row.index + (up ? -1 : 1)]
  return anchor === undefined ? null : collectionMove(rows, source, anchor, up ? 'before' : 'after')
}

export function collectionDropPosition(rect: Pick<DOMRectReadOnly, 'left' | 'top' | 'width' | 'height'>,
  x: number, y: number, horizontal: boolean, rtl: boolean): Placement {
  const before = horizontal ? x < rect.left + rect.width / 2 : y < rect.top + rect.height / 2
  return (horizontal && rtl ? !before : before) ? 'before' : 'after'
}
