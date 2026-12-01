import type { Entry, MovePage, Tree, TreeMove } from './types.ts'

export interface ReorderRow {
  entry: Entry
  siblings: Entry[]
  index: number
  revision: string
  childPageRevision: string
}

function hasOrderGroup(entry: Entry) {
  switch (entry.kind) {
    case 'book': return entry.scope === null && entry.parent === null
    case 'page': return entry.scope === null && entry.parent !== null
    case 'tag': return entry.parent === null ? entry.scope === 'workshop' : entry.scope === 'book'
  }
}

export function reorderRows(tree: Tree) {
  const groupKey = (parent: string | null, kind: Entry['kind']) => JSON.stringify([parent, kind])
  const revisions = new Map(tree.order_versions?.map(group =>
    [groupKey(group.parent, group.kind), group.revision]))
  const groups = new Map<string, Entry[]>()
  for (const entry of tree.entries) {
    if (entry.workshop !== tree.workshop.key || !hasOrderGroup(entry)) continue
    // 表示上はルートに補われた行も、保存時の親が異なれば別の兄弟として扱う。
    const key = groupKey(entry.parent, entry.kind)
    const siblings = groups.get(key)
    if (siblings) siblings.push(entry)
    else groups.set(key, [entry])
  }
  const rows = new Map<string, ReorderRow>()
  for (const [key, siblings] of groups) {
    const revision = revisions.get(key) ?? '0'
    siblings.forEach((entry, index) => rows.set(entry.key, {
      entry, siblings, index, revision,
      childPageRevision: revisions.get(groupKey(entry.key, 'page')) ?? '0',
    }))
  }
  return rows
}

type Rows = ReadonlyMap<string, ReorderRow>
type Placement = MovePage['placement']

export function rowPlacement(source: Entry, target: Entry, fraction: number): Placement | 'tag-boundary' | null {
  if (!(fraction >= 0 && fraction < 1)) return null
  if ((source.kind === 'tag') !== (target.kind === 'tag')) return 'tag-boundary'
  if (source.kind === 'page') {
    if (target.kind === 'book') return 'last'
    if (target.kind === 'page') {
      if (fraction < 0.25) return 'before'
      return fraction < 0.75 ? 'last' : 'after'
    }
  }
  return fraction < 0.5 ? 'before' : 'after'
}

// Bookまでの経路を取得する。壊れた親参照を移動先として使わない。
export function parentPath(rows: Rows, key: string | null): string[] | null {
  const path = new Set<string>()
  while (key !== null && !path.has(key)) {
    const entry = rows.get(key)?.entry
    if (!entry || entry.kind === 'tag') return null
    path.add(key)
    if (entry.kind === 'book') return [...path]
    key = entry.parent
  }
  return null
}

export function treeMove(rows: Rows, picked: ReorderRow, targetKey: string, placement: Placement): TreeMove | null {
  const { entry, revision } = picked
  const sourceKey = entry.key
  const source = rows.get(sourceKey)
  const target = rows.get(targetKey)
  if (!source || !target || sourceKey === targetKey) return null
  if (source.entry.workshop !== entry.workshop || source.entry.kind !== entry.kind
    || source.entry.parent !== entry.parent || source.revision !== revision || source.index !== picked.index) return null

  if (placement !== 'last' && source.siblings === target.siblings) {
    if (target.index === source.index + (placement === 'before' ? 1 : -1)) return null
    return { source_key: sourceKey, anchor_key: targetKey, placement, base_revision: revision }
  }

  if (entry.kind !== 'page' || entry.parent === null || target.entry.kind === 'tag') return null
  if (placement !== 'last' && target.entry.kind !== 'page') return null
  const parent = placement === 'last' ? targetKey : target.entry.parent
  if (parent === null || !parentPath(rows, entry.parent)) return null
  const path = parentPath(rows, parent)
  if (!path || path.includes(sourceKey)) return null
  return {
    source_key: sourceKey, source_parent_key: entry.parent, destination_parent_key: parent,
    anchor_key: placement === 'last' ? null : targetKey, placement,
    source_revision: revision,
    destination_revision: placement === 'last' ? target.childPageRevision : target.revision,
  }
}

export function tagBoundaryMove(rows: Rows, picked: ReorderRow, target: ReorderRow) {
  const tag = picked.entry.kind === 'tag' ? rows.get(picked.entry.key) : target
  if (!tag || tag.entry.kind !== 'tag') return null
  const firstTag = tag.siblings[0]
  let input: TreeMove | null

  switch (picked.entry.kind) {
    case 'page': {
      const book = rows.get(tag.entry.parent ?? '')?.entry
      if (tag.entry.scope !== 'book' || book?.kind !== 'book') return null
      if (picked.entry.parent === book.key && picked.index === picked.siblings.length - 1) return null
      input = treeMove(rows, picked, book.key, 'last')
      break
    }
    case 'book': {
      if (tag.entry.scope !== 'workshop') return null
      // Tag行は表示上のドロップ先。保存にはBookの兄弟グループ内の基準行を使う。
      input = treeMove(rows, picked, picked.siblings.at(-1)!.key, 'after')
      break
    }
    case 'tag': {
      const book = parentPath(rows, target.entry.key)?.at(-1)
      if (!book || (tag.entry.scope === 'book' && tag.entry.parent !== book)) return null
      input = treeMove(rows, picked, firstTag.key, 'before')
      break
    }
  }
  return input && { input, firstTag }
}
