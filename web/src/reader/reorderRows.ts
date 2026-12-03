import type { Entry, MovePage, Tree, TreeMove } from './types.ts'

export interface ReorderRow {
  entry: Entry
  siblings: Entry[]
  index: number
  revision: string
  childPages: readonly Entry[]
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
      childPages: groups.get(groupKey(entry.key, 'page')) ?? [],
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

function reachable(rows: Rows, entry: Entry) {
  if (entry.kind === 'tag') {
    return entry.parent === null || rows.get(entry.parent)?.entry.kind === 'book'
  }
  return parentPath(rows, entry.key) !== null
}

export function moveRoots(rows: Rows, selection: { effective: ReadonlySet<string>; roots: readonly string[] },
  pickedKey: string): ReorderRow[] | null {
  const keys = selection.effective.has(pickedKey) ? selection.roots : [pickedKey]
  const first = rows.get(keys[0])
  if (!first) return null
  if (keys.length === 1) return [first]
  const roots: ReorderRow[] = []
  for (const key of keys) {
    const row = rows.get(key)
    if (!row || row.entry.kind !== first.entry.kind || !reachable(rows, row.entry)
      || (row.entry.kind !== 'page' && row.siblings !== first.siblings)) return null
    roots.push(row)
  }
  return roots
}

function inBranch(rows: Rows, entry: Entry, roots: ReadonlySet<string>) {
  if (roots.has(entry.key)) return true
  const path = parentPath(rows, entry.parent)
  return path?.some(key => roots.has(key)) ?? false
}

export function treeMove(rows: Rows, picked: ReorderRow | readonly ReorderRow[], targetKey: string,
  placement: Placement): TreeMove | null {
  const roots = 'entry' in picked ? [picked] : picked
  const first = roots[0]
  const target = rows.get(targetKey)
  if (!first || !target) return null
  for (const { entry, revision, index } of roots) {
    const source = rows.get(entry.key)
    if (!source || entry.kind !== first.entry.kind || source.entry.workshop !== entry.workshop || source.entry.kind !== entry.kind
      || source.entry.parent !== entry.parent || source.revision !== revision || source.index !== index) return null
  }

  const { entry, revision } = first
  const keys = new Set(roots.map(row => row.entry.key))
  if (keys.size !== roots.length || inBranch(rows, target.entry, keys)) return null
  const last = placement === 'last'
  if (last ? entry.kind !== 'page' || target.entry.kind === 'tag' : target.entry.kind !== entry.kind) return null
  const parent = last ? targetKey : target.entry.parent
  const sameParent = roots.every(row => row.entry.parent === parent)
  if (roots.length === 1 && sameParent && !last) {
    if (target.index === first.index + (placement === 'before' ? 1 : -1)) return null
    return { source_key: entry.key, anchor_key: targetKey, placement, base_revision: revision }
  }
  if ((last || !sameParent) && (
    entry.kind !== 'page' || !parentPath(rows, parent) || roots.some(row => !parentPath(rows, row.entry.parent))
  )) return null

  const siblings = last ? target.childPages : target.siblings
  const remaining = siblings.filter(sibling => !keys.has(sibling.key))
  const anchorIndex = last ? remaining.length : remaining.findIndex(sibling => sibling.key === targetKey)
  if (anchorIndex === -1) return null
  const insertion = anchorIndex + Number(placement === 'after')
  if (sameParent) {
    const inserted = [...remaining.slice(0, insertion), ...roots.map(row => row.entry), ...remaining.slice(insertion)]
    if (inserted.every((sibling, index) => sibling.key === siblings[index]?.key)) return null
  }

  const destination = {
    destination_parent_key: parent,
    anchor_key: last ? null : targetKey,
    placement,
    destination_revision: last ? target.childPageRevision : target.revision,
  }
  const entries = roots.map(row => ({
    source_key: row.entry.key, source_parent_key: row.entry.parent, source_revision: row.revision,
  }))
  if (entries.length > 1) return { entries, ...destination }
  if (entry.parent === null || parent === null) return null
  return { ...entries[0], ...destination, source_parent_key: entry.parent, destination_parent_key: parent }
}

export function tagBoundaryMove(rows: Rows, picked: ReorderRow | readonly ReorderRow[], target: ReorderRow) {
  const roots = 'entry' in picked ? [picked] : picked
  const first = roots[0]
  const keys = new Set(roots.map(row => row.entry.key))
  if (!first || inBranch(rows, target.entry, keys)) return null
  const tag = first.entry.kind === 'tag' ? rows.get(first.entry.key) : target
  if (!tag || tag.entry.kind !== 'tag') return null
  const firstTag = tag.siblings[0]
  let input: TreeMove | null

  switch (first.entry.kind) {
    case 'page': {
      const book = rows.get(tag.entry.parent ?? '')?.entry
      if (tag.entry.scope !== 'book' || book?.kind !== 'book') return null
      input = treeMove(rows, roots, book.key, 'last')
      break
    }
    case 'book': {
      if (tag.entry.scope !== 'workshop') return null
      // Tag行は表示上のドロップ先。保存にはBookの兄弟グループ内の基準行を使う。
      const anchor = first.siblings.findLast(sibling => !keys.has(sibling.key))
      input = anchor ? treeMove(rows, roots, anchor.key, 'after') : null
      break
    }
    case 'tag': {
      const book = parentPath(rows, target.entry.key)?.at(-1)
      if (!book || (tag.entry.scope === 'book' && tag.entry.parent !== book)) return null
      const anchor = tag.siblings.find(sibling => !keys.has(sibling.key))
      input = anchor ? treeMove(rows, roots, anchor.key, 'before') : null
      break
    }
  }
  return input && { input, firstTag }
}

export function dropTreeMove(rows: Rows, roots: readonly ReorderRow[], target: ReorderRow, fraction: number) {
  if (!roots.length || (roots.length > 1 && !reachable(rows, target.entry))) return null
  const placement = rowPlacement(roots[0].entry, target.entry, fraction)
  if (!placement) return null
  if (placement === 'tag-boundary') {
    const move = tagBoundaryMove(rows, roots, target)
    return move && { ...move, marker: 'last', destination: {
      tag: 'Local Tagの先頭', page: 'Book直下のPageの末尾', book: 'WorkShopのBookの末尾',
    }[roots[0].entry.kind] }
  }
  const input = treeMove(rows, roots, target.entry.key, placement)
  return input && { input, marker: placement, destination: moveDestination(target.entry, input), firstTag: null }
}

function moveDestination(target: Entry, input: TreeMove) {
  const position = { before: '前', after: '後', last: '子Pageの末尾' }[input.placement]
  return `「${target.title}」の${position}`
}

export function keyboardTreeMove(rows: Rows, roots: readonly ReorderRow[], up: boolean) {
  const first = roots[0]
  if (!first || roots.some(row => row.siblings !== first.siblings)) return null
  const edge = up ? first : roots.at(-1)!
  const anchor = edge.siblings[edge.index + (up ? -1 : 1)]
  if (!anchor) return null
  const input = treeMove(rows, roots, anchor.key, up ? 'before' : 'after')
  return input && { input, destination: moveDestination(anchor, input) }
}
